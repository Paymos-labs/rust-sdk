//! Discovery, rates, project payment methods, withdrawal estimation, `max_fee`, and RFC 9457
//! `ProblemDetails` extension tests through the public HTTP client.

use std::time::Duration;

use base64::Engine as _;
use hmac::{Hmac, KeyInit, Mac};
use paymos::{
    ApiErrorKind, CreateWithdrawalRequest, Error, EstimateWithdrawalRequest, PaymosClient,
    RatesParams, WithdrawalListParams, SDK_VERSION,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

struct Response {
    status: u16,
    body: Value,
}

impl Response {
    const fn new(status: u16, body: Value) -> Self {
        Self { status, body }
    }
}

struct TestServer {
    base_url: String,
    requests: mpsc::Receiver<String>,
    task: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn start(responses: Vec<Response>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let (sender, requests) = mpsc::channel(responses.len().max(1));
        let task = tokio::spawn(async move {
            for response in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                sender.send(read_request(&mut socket).await).await.unwrap();
                let body = response.body.to_string();
                let content_type = if response.status >= 400 {
                    "application/problem+json"
                } else {
                    "application/json"
                };
                let headers = format!(
                    "HTTP/1.1 {} Stub\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    response.status,
                    body.len()
                );
                socket.write_all(headers.as_bytes()).await.unwrap();
                socket.write_all(body.as_bytes()).await.unwrap();
            }
        });
        Self {
            base_url,
            requests,
            task,
        }
    }

    async fn raw_requests(mut self) -> Vec<String> {
        tokio::time::timeout(Duration::from_secs(5), self.task)
            .await
            .expect("all expected HTTP requests")
            .unwrap();
        let mut received = Vec::new();
        while let Some(request) = self.requests.recv().await {
            received.push(request);
        }
        received
    }
}

async fn read_request(socket: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 4096];
    let header_end = loop {
        let read = socket.read(&mut buffer).await.unwrap();
        assert_ne!(read, 0, "request headers");
        bytes.extend_from_slice(&buffer[..read]);
        if let Some(position) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
            break position + 4;
        }
    };
    let headers = String::from_utf8_lossy(&bytes[..header_end]);
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().unwrap())
        })
        .unwrap_or(0);
    while bytes.len() < header_end + content_length {
        let read = socket.read(&mut buffer).await.unwrap();
        assert_ne!(read, 0, "request body");
        bytes.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8(bytes).unwrap()
}

fn client(server: &TestServer) -> PaymosClient {
    PaymosClient::builder("pk_test_key", "sk_test_secret")
        .base_url(&server.base_url)
        .timeout(Duration::from_secs(2))
        .base_delay(Duration::ZERO)
        .max_retries(0)
        .build()
        .unwrap()
}

fn vectors() -> Value {
    let contract: Value =
        serde_json::from_str(include_str!("../conformance/contract.json")).unwrap();
    contract["vectors"].clone()
}

fn header_value<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    let head = request.split_once("\r\n\r\n").map_or(request, |(h, _)| h);
    head.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

fn request_target(request: &str) -> (&str, &str) {
    let mut parts = request.lines().next().unwrap().split_whitespace();
    (parts.next().unwrap(), parts.next().unwrap())
}

fn request_body_raw(request: &str) -> &str {
    request.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

fn assert_signed(request: &str, expected_method: &str, expected_target: &str) {
    let (method, target) = request_target(request);
    assert_eq!(method, expected_method);
    assert_eq!(target, expected_target);
    assert_eq!(
        header_value(request, "user-agent"),
        Some(format!("paymos-rust/{SDK_VERSION}").as_str())
    );
    let timestamp = header_value(request, "x-request-timestamp").expect("X-Request-Timestamp");
    let (path, query) = target
        .split_once('?')
        .map_or((target, String::new()), |(p, q)| (p, format!("?{q}")));
    let raw_body = request_body_raw(request);
    let body_hash = if raw_body.is_empty() {
        String::new()
    } else {
        hex::encode(Sha256::digest(raw_body.as_bytes()))
    };
    let canonical = format!("{timestamp}\n{method}\n{path}\n{query}\n{body_hash}");
    let mut mac = Hmac::<Sha256>::new_from_slice(b"sk_test_secret").unwrap();
    mac.update(canonical.as_bytes());
    let expected = format!(
        "HMAC-SHA256 pk_test_key:{}",
        base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())
    );
    assert_eq!(
        header_value(request, "authorization"),
        Some(expected.as_str())
    );
}

#[tokio::test]
async fn catalog_is_anonymous_and_forward_compatible() {
    let contract_response = vectors()["catalog"]["get"]["response"].clone();
    let future_response = json!({
        "min_invoice_usd": "1.00",
        "max_invoice_usd": "1000000.00",
        "fiat_currencies": ["USD", "EUR"],
        "items": [
            {
                "currency": "NATIVE",
                "network": "FUTURE_L3",
                "chain_id": 999_999,
                "token_decimals": 18,
                "withdrawal_amount_precision": 18,
                "contract_address": null,
                "deposit_status": "maintenance_v2",
                "withdrawal_status": "deprecated_v2",
                "min_deposit": null,
                "min_withdrawal": null
            }
        ]
    });
    let server = TestServer::start(vec![
        Response::new(200, contract_response),
        Response::new(200, future_response),
    ])
    .await;
    let client = client(&server);

    let catalog = client.catalog().get().await.unwrap();
    assert_eq!(catalog.min_invoice_usd, "1.00");
    assert_eq!(catalog.max_invoice_usd, "1000000.00");
    assert_eq!(catalog.fiat_currencies, vec!["USD", "EUR"]);
    assert_eq!(catalog.items.len(), 1);
    assert_eq!(catalog.items[0].currency, "USDT");
    assert_eq!(catalog.items[0].network, "TRC20");
    assert_eq!(catalog.items[0].chain_id, 728_126_428);
    assert_eq!(catalog.items[0].token_decimals, 6);
    assert_eq!(catalog.items[0].withdrawal_amount_precision, 6);
    assert_eq!(catalog.items[0].deposit_status, "available");
    assert_eq!(catalog.items[0].withdrawal_status, "available");
    assert_eq!(catalog.items[0].min_deposit.as_deref(), Some("1"));
    assert_eq!(catalog.items[0].min_withdrawal.as_deref(), Some("1"));

    let future = client.catalog().get().await.unwrap();
    assert_eq!(future.items[0].network, "FUTURE_L3");
    assert_eq!(future.items[0].deposit_status, "maintenance_v2");
    assert_eq!(future.items[0].withdrawal_status, "deprecated_v2");
    assert!(future.items[0].contract_address.is_none());
    assert!(future.items[0].min_deposit.is_none());
    assert!(future.items[0].min_withdrawal.is_none());

    let requests = server.raw_requests().await;
    for request in &requests {
        assert_eq!(request_target(request), ("GET", "/v1/catalog"));
        assert!(header_value(request, "authorization").is_none());
        assert!(header_value(request, "x-request-timestamp").is_none());
        assert_eq!(
            header_value(request, "user-agent"),
            Some(format!("paymos-rust/{SDK_VERSION}").as_str())
        );
    }
}

#[tokio::test]
async fn rates_signs_sorted_repeatable_filters() {
    let response = vectors()["rates"]["get"]["response"].clone();
    let server = TestServer::start(vec![
        Response::new(200, response.clone()),
        Response::new(200, response),
    ])
    .await;
    let client = client(&server);

    let defaults = client.rates().get(&RatesParams::default()).await.unwrap();
    assert_eq!(defaults.items.len(), 1);
    assert_eq!(defaults.items[0].currency, "USDT");
    assert_eq!(defaults.items[0].fiat, "USD");
    assert_eq!(defaults.items[0].rate, "1");
    assert_eq!(defaults.items[0].as_of, 1_766_700_000);

    let filtered = client
        .rates()
        .get(&RatesParams {
            currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
            fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
        })
        .await
        .unwrap();
    assert_eq!(filtered.items[0].rate, "1");

    let empty_err = client
        .rates()
        .get(&RatesParams {
            currency: Some(Vec::new()),
            fiat: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(empty_err, Error::InvalidArgument(_)));

    let requests = server.raw_requests().await;
    assert_signed(&requests[0], "GET", "/v1/rates");
    assert_signed(
        &requests[1],
        "GET",
        "/v1/rates?currency=USDC&currency=USDT&fiat=EUR&fiat=USD",
    );
}

#[tokio::test]
async fn project_payment_methods_encodes_id_and_decodes_contract() {
    let contract_response = vectors()["projects"]["payment_methods"]["response"].clone();
    let future_response = json!({
        "project_id": "prj/1 a",
        "is_test": true,
        "min_invoice_usd": "2.00",
        "max_invoice_usd": "5000.00",
        "max_deposit_usd": null,
        "customer_fee_percent": 50,
        "payment_window_seconds": 3600,
        "fiat_currencies": ["USD"],
        "items": [
            {
                "currency": "TON",
                "network": "FUTURE_TON_V2",
                "chain_id": -239,
                "token_decimals": 9,
                "contract_address": null,
                "status": "scheduled_pause",
                "min_deposit": null
            }
        ]
    });
    let server = TestServer::start(vec![
        Response::new(200, contract_response),
        Response::new(200, future_response),
    ])
    .await;
    let client = client(&server);

    let methods = client.projects().payment_methods("prj_1").await.unwrap();
    assert_eq!(methods.project_id, "prj_1");
    assert!(!methods.is_test);
    assert_eq!(methods.max_deposit_usd.as_deref(), Some("50000.00"));
    assert_eq!(methods.customer_fee_percent, 0);
    assert_eq!(methods.payment_window_seconds, 1800);
    assert_eq!(methods.fiat_currencies, vec!["USD", "EUR"]);
    assert_eq!(methods.items[0].network, "TRC20");
    assert_eq!(methods.items[0].status, "available");
    assert_eq!(methods.items[0].min_deposit.as_deref(), Some("1"));

    let encoded = client.projects().payment_methods("prj/1 a").await.unwrap();
    assert!(encoded.is_test);
    assert!(encoded.max_deposit_usd.is_none());
    assert_eq!(encoded.customer_fee_percent, 50);
    assert_eq!(encoded.payment_window_seconds, 3600);
    assert_eq!(encoded.items[0].network, "FUTURE_TON_V2");
    assert_eq!(encoded.items[0].status, "scheduled_pause");
    assert!(encoded.items[0].contract_address.is_none());
    assert!(encoded.items[0].min_deposit.is_none());

    let blank_err = client.projects().payment_methods(" ").await.unwrap_err();
    assert!(matches!(blank_err, Error::InvalidArgument(_)));

    let requests = server.raw_requests().await;
    assert_signed(&requests[0], "GET", "/v1/projects/prj_1/payment-methods");
    assert_signed(
        &requests[1],
        "GET",
        "/v1/projects/prj%2F1%20a/payment-methods",
    );
}

#[tokio::test]
async fn withdrawal_options_decodes_available_paused_and_limits() {
    let contract_response = vectors()["withdrawals"]["options"]["response"].clone();
    let paused_response = json!({
        "is_test": true,
        "items": [
            {
                "currency": "USDT",
                "network": "FUTURE_CHAIN",
                "chain_id": 777_777,
                "token_decimals": 18,
                "withdrawal_amount_precision": 6,
                "status": "paused_v2"
            }
        ],
        "limits": {
            "max_amount_usd": null,
            "max_active": null,
            "free_slots": null,
            "whitelist_required": true
        }
    });
    let server = TestServer::start(vec![
        Response::new(200, contract_response),
        Response::new(200, paused_response),
    ])
    .await;
    let client = client(&server);

    let options = client.withdrawals().options().await.unwrap();
    assert!(!options.is_test);
    assert_eq!(options.items[0].network, "TRC20");
    assert_eq!(options.items[0].fee.as_deref(), Some("0.85"));
    assert_eq!(
        options.items[0].cold_destination_fee.as_deref(),
        Some("1.7")
    );
    assert_eq!(options.limits.max_amount_usd.as_deref(), Some("50000.00"));
    assert_eq!(options.limits.max_active, Some(20));
    assert_eq!(options.limits.free_slots, Some(19));
    assert!(!options.limits.whitelist_required);

    let paused = client.withdrawals().options().await.unwrap();
    assert!(paused.is_test);
    assert_eq!(paused.items[0].network, "FUTURE_CHAIN");
    assert_eq!(paused.items[0].status, "paused_v2");
    assert!(paused.items[0].min_amount.is_none());
    assert!(paused.items[0].fee.is_none());
    assert!(paused.items[0].cold_destination_fee.is_none());
    assert!(paused.limits.max_amount_usd.is_none());
    assert!(paused.limits.max_active.is_none());
    assert!(paused.limits.free_slots.is_none());
    assert!(paused.limits.whitelist_required);

    let requests = server.raw_requests().await;
    assert_signed(&requests[0], "GET", "/v1/withdrawals/options");
    assert_signed(&requests[1], "GET", "/v1/withdrawals/options");
}

#[tokio::test]
async fn withdrawal_estimate_serializes_optional_fields_and_blockers() {
    let estimate_vector = vectors()["withdrawals"]["estimate"].clone();
    let blocked_response = json!({
        "currency": "USDT",
        "network": "FUTURE_NET",
        "token_decimals": 18,
        "withdrawal_amount_precision": 6,
        "min_amount": "0.000001",
        "fee": "0.5",
        "cold_destination_fee": null,
        "destination_state": "future_probe_state",
        "priced_blind": true,
        "binding": false,
        "estimated_at": 1_766_700_001,
        "amount": null,
        "recipient_amount": null,
        "total_debit": null,
        "available_balance": "10.000001",
        "sufficient_balance": null,
        "blockers": ["whitelist_required", "future_policy_blocker"]
    });
    let server = TestServer::start(vec![
        Response::new(200, estimate_vector["response"].clone()),
        Response::new(200, blocked_response),
    ])
    .await;
    let client = client(&server);

    let full = client
        .withdrawals()
        .estimate(&EstimateWithdrawalRequest {
            currency: "USDT".to_owned(),
            network: "TRC20".to_owned(),
            destination_address: Some("TF5sU8ARfUXFwxrdHoQbnU8iEtmkuG8Mpk".to_owned()),
            amount: Some("10".to_owned()),
        })
        .await
        .unwrap();
    assert_eq!(full.fee, "1.7");
    assert_eq!(full.cold_destination_fee.as_deref(), Some("1.7"));
    assert_eq!(full.destination_state, "cold");
    assert!(!full.priced_blind);
    assert!(!full.binding);
    assert_eq!(full.estimated_at, 1_766_700_000);
    assert_eq!(full.total_debit.as_deref(), Some("11.7"));
    assert_eq!(full.sufficient_balance, Some(true));
    assert_eq!(full.blockers, Vec::<String>::new());

    let minimal = client
        .withdrawals()
        .estimate(&EstimateWithdrawalRequest {
            currency: "USDT".to_owned(),
            network: "FUTURE_NET".to_owned(),
            destination_address: None,
            amount: None,
        })
        .await
        .unwrap();
    assert_eq!(minimal.destination_state, "future_probe_state");
    assert!(minimal.priced_blind);
    assert!(minimal.amount.is_none());
    assert!(minimal.recipient_amount.is_none());
    assert!(minimal.total_debit.is_none());
    assert!(minimal.sufficient_balance.is_none());
    assert_eq!(
        minimal.blockers,
        vec!["whitelist_required", "future_policy_blocker"]
    );

    let invalid = client
        .withdrawals()
        .estimate(&EstimateWithdrawalRequest {
            currency: " ".to_owned(),
            network: "TRC20".to_owned(),
            destination_address: None,
            amount: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(invalid, Error::InvalidArgument(_)));

    let requests = server.raw_requests().await;
    assert_signed(&requests[0], "POST", "/v1/withdrawals/estimate");
    let full_body: Value = serde_json::from_str(request_body_raw(&requests[0])).unwrap();
    assert_eq!(full_body, estimate_vector["body"]);

    assert_signed(&requests[1], "POST", "/v1/withdrawals/estimate");
    let minimal_body: Value = serde_json::from_str(request_body_raw(&requests[1])).unwrap();
    assert_eq!(
        minimal_body,
        json!({"currency": "USDT", "network": "FUTURE_NET"})
    );
}

#[tokio::test]
async fn create_withdrawal_max_fee_and_list_chain_fields() {
    let controls_body = vectors()["withdrawals"]["create_controls"]["body"].clone();
    let withdrawal_json = json!({
        "withdrawal_id": "wdr_1",
        "external_order_id": "payout-order-1",
        "status": "created",
        "is_final": false,
        "is_test": true,
        "amount": "10",
        "fee": "0.85",
        "currency": "USDT",
        "network": "TRC20",
        "destination_address": "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7",
        "created_at": 1_700_000_000
    });
    let list_json = json!({
        "items": [
            {
                "withdrawal_id": "wdr_done",
                "external_order_id": "ord_1",
                "status": "completed",
                "is_final": true,
                "is_test": false,
                "amount": "10",
                "fee": "0.85",
                "currency": "USDT",
                "network": "TRC20",
                "destination_address": "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7",
                "tx_hash": "0xabc123",
                "explorer_url": "https://tronscan.org/#/transaction/0xabc123",
                "created_at": 1_700_000_000,
                "completed_at": 1_700_000_050
            },
            {
                "withdrawal_id": "wdr_pending",
                "external_order_id": "ord_2",
                "status": "created",
                "is_final": false,
                "is_test": false,
                "amount": "20",
                "currency": "USDT",
                "network": "BEP20",
                "destination_address": "0x1234",
                "created_at": 1_700_000_010
            }
        ],
        "next_cursor": null
    });
    let server = TestServer::start(vec![
        Response::new(201, withdrawal_json.clone()),
        Response::new(201, withdrawal_json),
        Response::new(200, list_json),
    ])
    .await;
    let client = client(&server);

    client
        .withdrawals()
        .create(&CreateWithdrawalRequest {
            destination_address: "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".to_owned(),
            network: "TRC20".to_owned(),
            currency: "USDT".to_owned(),
            amount: "10".to_owned(),
            external_order_id: "payout-order-1".to_owned(),
            max_fee: Some("1.00".to_owned()),
        })
        .await
        .unwrap();
    client
        .withdrawals()
        .create(&CreateWithdrawalRequest {
            destination_address: "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".to_owned(),
            network: "TRC20".to_owned(),
            currency: "USDT".to_owned(),
            amount: "10".to_owned(),
            external_order_id: "payout-order-2".to_owned(),
            max_fee: None,
        })
        .await
        .unwrap();
    let page = client
        .withdrawals()
        .list(&WithdrawalListParams::default())
        .await
        .unwrap();
    assert_eq!(page.items[0].tx_hash.as_deref(), Some("0xabc123"));
    assert_eq!(
        page.items[0].explorer_url.as_deref(),
        Some("https://tronscan.org/#/transaction/0xabc123")
    );
    assert!(page.items[1].tx_hash.is_none());
    assert!(page.items[1].explorer_url.is_none());

    let requests = server.raw_requests().await;
    let with_fee: Value = serde_json::from_str(request_body_raw(&requests[0])).unwrap();
    assert_eq!(with_fee, controls_body);
    let without_fee: Value = serde_json::from_str(request_body_raw(&requests[1])).unwrap();
    assert!(!without_fee.as_object().unwrap().contains_key("max_fee"));
}

#[tokio::test]
async fn problem_details_extensions_decode_fee_exceeded_and_idempotency_conflict() {
    let problems = vectors()["problem_details"].clone();
    let malformed = json!({
        "type": "about:blank",
        "title": "Conflict",
        "status": 400,
        "detail": "status mismatch",
        "code": "withdrawal_fee_exceeded",
        "actual_fee": "1.7"
    });
    let server = TestServer::start(vec![
        Response::new(409, problems["withdrawal_fee_exceeded"].clone()),
        Response::new(409, problems["withdrawal_idempotency_conflict"].clone()),
        Response::new(409, malformed),
    ])
    .await;
    let client = client(&server);

    let request = CreateWithdrawalRequest {
        destination_address: "TLa".to_owned(),
        network: "TRC20".to_owned(),
        currency: "USDT".to_owned(),
        amount: "10".to_owned(),
        external_order_id: "ord_1".to_owned(),
        max_fee: Some("1.0".to_owned()),
    };

    match client.withdrawals().create(&request).await.unwrap_err() {
        Error::Api(error) => {
            assert_eq!(error.status, 409);
            assert_eq!(error.kind, ApiErrorKind::Conflict);
            assert_eq!(error.code.as_deref(), Some("withdrawal_fee_exceeded"));
            assert_eq!(error.actual_fee.as_deref(), Some("1.7"));
            assert_eq!(error.max_fee.as_deref(), Some("1.0"));
            assert!(error.existing_withdrawal_id.is_none());
            assert!(error.conflicting_fields.is_none());
        }
        other => panic!("expected Api error, got {other:?}"),
    }

    match client.withdrawals().create(&request).await.unwrap_err() {
        Error::Api(error) => {
            assert_eq!(error.status, 409);
            assert_eq!(error.kind, ApiErrorKind::Conflict);
            assert_eq!(
                error.code.as_deref(),
                Some("withdrawal_idempotency_conflict")
            );
            assert_eq!(
                error.existing_withdrawal_id.as_deref(),
                Some("wdr_74BPZFhr9qy9Uz2fbRkdJX")
            );
            assert_eq!(
                error.conflicting_fields,
                Some(vec!["amount".to_owned(), "network".to_owned()])
            );
            assert!(error.actual_fee.is_none());
            assert!(error.max_fee.is_none());
        }
        other => panic!("expected Api error, got {other:?}"),
    }

    match client.withdrawals().options().await.unwrap_err() {
        Error::Api(error) => {
            assert!(error.code.is_none());
            assert!(error.actual_fee.is_none());
            assert!(error.max_fee.is_none());
            assert!(error.existing_withdrawal_id.is_none());
            assert!(error.conflicting_fields.is_none());
        }
        other => panic!("expected Api error, got {other:?}"),
    }

    let _ = server.raw_requests().await;
}

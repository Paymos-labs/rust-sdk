# Paymos Rust SDK

[English](README.md) | [简体中文](README.zh-CN.md) | [Русский](README.ru.md) | [Español](README.es.md) | **Deutsch** | [Türkçe](README.tr.md)

Offizieller asynchroner Rust-Client für die [Paymos Merchant API](https://paymos.io/de/docs). Bietet typisierte Rechnungen, Auszahlungen, Rückerstattungen, Salden, statische Kunden-Wallets mit ihrem Feed bestätigter Einzahlungen, Cursor-Paginierung, strukturierte Fehler, automatische Request-Signierung, sichere Wiederholungsversuche und Webhook-Signaturprüfung anhand des unveränderten Request-Bodys.

[![Video ansehen: Paymos-API-Schnellstart in 10 Minuten — von der Sandbox bis zu signierten Webhooks](https://i.ytimg.com/vi/aHQfHszuRBo/maxresdefault.jpg)](https://www.youtube.com/watch?v=aHQfHszuRBo)

> **Video-Walkthrough (1:22, Untertitel in 6 Sprachen):** [Auf YouTube ansehen](https://www.youtube.com/watch?v=aHQfHszuRBo)

## Voraussetzungen

- Rust 1.86 oder neuer;
- Tokio-Laufzeitumgebung;
- ein serverseitiger Paymos Payment- oder Payout-API-Schlüssel.

Geben Sie ein API-Secret niemals in Browser-JavaScript, einer mobilen Binärdatei, einer URL oder einem Log preis.

## Installation

```bash
cargo add paymos
```

## Rechnung erstellen

```rust,no_run
use paymos::{CreateInvoiceRequest, InvoiceProduct, PaymosClient};

#[tokio::main]
async fn main() -> Result<(), paymos::Error> {
    let paymos = PaymosClient::new(
        std::env::var("PAYMOS_API_KEY").expect("PAYMOS_API_KEY is required"),
        std::env::var("PAYMOS_API_SECRET").expect("PAYMOS_API_SECRET is required"),
    )?;

    // Compatible amount-only call (products omitted on wire via None)
    let invoice = paymos
        .invoices()
        .create(&CreateInvoiceRequest {
            project_id: "prj_xxxxxxxxxxxx".to_owned(),
            amount: "49.95".to_owned(),
            currency: "USD".to_owned(),
            external_order_id: "order_123".to_owned(),
            network: None,
            customer_fee_percent: None,
            client_id: None,
            products: None,
        })
        .await?;

    println!("{}", invoice.payment_url);
    Ok(())
}
```

Geldbeträge werden immer als Dezimal-`String` mit Punkt übergeben und zurückgegeben — konvertieren Sie sie niemals über binäre Gleitkommazahlen.

### Produktpositionen (`products[]`)

Übergeben Sie `products: Some(vec![...])` (`1..=50` `paymos::InvoiceProduct`-Einträge), um Kaufdetails auf der gehosteten Checkout-Seite anzuzeigen, oder `products: None` für eine kompatible reine Betragsrechnung (`amount-only`). Jedes `InvoiceProduct` benötigt `title` (<= 200 Unicode-Skalarwerte), ein positives `u32` `quantity` (`1..=2_147_483_647`) und einen Dezimal-`String` `unit_amount` (in der Rechnungswährung); das optionale `description` (Klartext, <= 2000 Skalarwerte) ist ein `Option<String>` und wird bei `None` nicht übertragen.

```rust,no_run
# use paymos::{CreateInvoiceRequest, InvoiceProduct, PaymosClient};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// 1-item invoice with optional description
let studio_pro = InvoiceProduct {
    title: "Studio Pro".to_owned(),
    description: Some("One-month access".to_owned()),
    quantity: 2,
    unit_amount: "24.50".to_owned(),
};

let single_invoice = paymos
    .invoices()
    .create(&CreateInvoiceRequest {
        project_id: "prj_xxxxxxxxxxxx".to_owned(),
        amount: "47.00".to_owned(),
        currency: "USD".to_owned(),
        external_order_id: "order_product_single".to_owned(),
        network: None,
        customer_fee_percent: None,
        client_id: None,
        products: Some(vec![studio_pro.clone()]),
    })
    .await?;

// Multi-item cart including a minimal 3-field item on the wire (description: None)
let cart_invoice = paymos
    .invoices()
    .create(&CreateInvoiceRequest {
        project_id: "prj_xxxxxxxxxxxx".to_owned(),
        amount: "59.00".to_owned(),
        currency: "USD".to_owned(),
        external_order_id: "order_product_multi".to_owned(),
        network: None,
        customer_fee_percent: None,
        client_id: None,
        products: Some(vec![
            studio_pro,
            InvoiceProduct {
                title: "Priority Support".to_owned(),
                description: None,
                quantity: 1,
                unit_amount: "12.00".to_owned(),
            },
        ]),
    })
    .await?;

if let Some(items) = &cart_invoice.order.products {
    for item in items {
        println!("{} x{} @ {}", item.title, item.quantity, item.unit_amount);
    }
}
# let _ = single_invoice;
# Ok(())
# }
```

- **Maßgeblicher `amount`:** `amount` ist der exakte Gesamtbetrag der Bestellung und wird niemals aus `sum(quantity * unit_amount)` neu berechnet.
- **Replay des ersten Erfolgs:** Das erste erfolgreiche Erstellen friert `order.products` auf der Rechnung ein. Eine Wiederholung derselben `external_order_id` mit unverändertem `(amount, currency, network)` liefert HTTP 200 mit dem ursprünglichen `Invoice` und `order.products`, selbst wenn `products` geändert wurde; eine Änderung von `(amount, currency, network)` liefert `Error::Api` mit HTTP `409` (`invoice_idempotency_conflict`). Ältere Rechnungen und `amount-only`-Rechnungen liefern `order.products == None`.
- **Webhooks:** Signierte Rechnungs-Webhooks enthalten kein `products`-Feld.

### Upgrade von `1.x` auf `2.0.0` (Breaking Change)

`paymos` `2.0.0` (`SDK_VERSION = "2.0.0"`) fügt `pub products: Option<Vec<InvoiceProduct>>` zu `CreateInvoiceRequest` und `Order` hinzu. Da `CreateInvoiceRequest` und `Order` öffentliche Felder haben und `Default` nicht implementieren, ist dies ein Quellcode-Breaking-Change für Struct-Literale und erschöpfende Struct-Patterns:

- Ergänzen Sie `products: None` in bestehenden `CreateInvoiceRequest { ... }`-Struct-Literalen, um exakt das kompatible `amount-only`-Anfrageverhalten beizubehalten.
- Ergänzen Sie `products` (oder `..`) beim Konstruieren oder Pattern-Matching von `paymos::Order`.
- Bestehende `1.x`-Clients bleiben für `amount-only`-Rechnungen auf Protokollebene mit dem Server kompatibel.

## Cursor-Paginierung

```rust,no_run
# use paymos::{InvoiceListParams, InvoiceStatus, PaymosClient};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
let mut pager = paymos.invoices().pager(
    InvoiceListParams {
        status: Some(vec![InvoiceStatus::Paid, InvoiceStatus::PaidOver]),
        ..InvoiceListParams::default()
    },
    None, // the safe default is 100 pages
)?;

while let Some(invoice) = pager.next().await? {
    println!("{}", invoice.invoice_id);
}
# Ok(())
# }
```

Der Pager stoppt am konfigurierten Seitenlimit und lehnt jeden mehrfach zurückgegebenen Cursor ab.

## Katalog, Wechselkurse und Zahlungsmethoden

```rust,no_run
# use paymos::{PaymosClient, RatesParams};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// Öffentlicher Asset- und Netzwerkkatalog — GET /v1/catalog (ohne API-Key und HMAC-Header)
let catalog = paymos.catalog().get().await?;

// Wechselkurse — GET /v1/rates (Payment-Key pk_ oder Payout-Key rk_)
let rates = paymos
    .rates()
    .get(&RatesParams {
        currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
        fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
    })
    .await?;

// Projekt-Zahlungsmethoden und payment_window_seconds — GET /v1/projects/{project_id}/payment-methods (pk_-Schlüssel)
let methods = paymos.projects().payment_methods("prj_xxxxxxxxxxxx").await?;
println!("{}s, {} methods", methods.payment_window_seconds, methods.items.len());
# let _ = (catalog, rates);
# Ok(())
# }
```

## Auszahlungen, Gebührenschätzung und Idempotenz

Prüfen Sie mit einem Payout-Schlüssel (`rk_test_...` oder `rk_live_...`) verfügbare Netzwerke, Mindestbeträge, Gebühren und eine Warm/Cold-Schätzung vor der Auszahlung:

```rust,no_run
# use paymos::{
#     CreateWithdrawalRequest, Error, EstimateWithdrawalRequest, PaymosClient,
#     WithdrawalListParams, WithdrawalStatus,
# };
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
let options = paymos.withdrawals().options().await?;
let estimate = paymos
    .withdrawals()
    .estimate(&EstimateWithdrawalRequest {
        currency: "USDT".to_owned(),
        network: "TRC20".to_owned(),
        destination_address: Some("TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".to_owned()),
        amount: Some("50.00".to_owned()),
    })
    .await?;
println!("{} ({}) blockers={:?}", estimate.fee, estimate.destination_state, estimate.blockers);

match paymos
    .withdrawals()
    .create(&CreateWithdrawalRequest {
        destination_address: "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".to_owned(),
        network: "TRC20".to_owned(),
        currency: "USDT".to_owned(),
        amount: "50.00".to_owned(),
        external_order_id: "payout_2026_05_01_001".to_owned(),
        max_fee: Some("2.00".to_owned()), // optionale Gebührenobergrenze
    })
    .await
{
    Ok(withdrawal) => println!("{}", withdrawal.withdrawal_id),
    Err(Error::Api(err)) if err.code.as_deref() == Some("withdrawal_fee_exceeded") => {
        eprintln!("{:?} > {:?}", err.actual_fee, err.max_fee);
    }
    Err(Error::Api(err)) if err.code.as_deref() == Some("withdrawal_idempotency_conflict") => {
        eprintln!("{:?}: {:?}", err.existing_withdrawal_id, err.conflicting_fields);
    }
    Err(err) => return Err(err),
}

// Nach dem Broadcast enthalten Listeneinträge optional tx_hash und explorer_url
let page = paymos
    .withdrawals()
    .list(&WithdrawalListParams {
        status: Some(vec![WithdrawalStatus::Completed]),
        limit: Some(20),
        ..WithdrawalListParams::default()
    })
    .await?;
for item in &page.items {
    println!("{} {:?} {:?}", item.withdrawal_id, item.tx_hash, item.explorer_url);
}
# let _ = options;
# Ok(())
# }
```

Mit `max_fee` lehnt der Server die Auszahlung per `409 withdrawal_fee_exceeded` (`err.actual_fee`, `err.max_fee`) ab, falls die aktuelle Gebühr darüber liegt. `withdrawals().create()` prüft Parameter bei Wiederholungen strikt: dieselbe `external_order_id` mit identischen Parametern liefert HTTP `200` samt `Idempotent-Replayed: true`, während abweichende Parameter `Error::Api` (`409 withdrawal_idempotency_conflict`) mit `err.existing_withdrawal_id` und `err.conflicting_fields` zurückgeben.

## Rechnungs-Rückerstattungen

```rust,no_run
# use paymos::{PaymosClient, RefundListParams, RefundMode};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
let refund = paymos
    .refunds()
    .create("inv_xxxxxxxxxxxx", RefundMode::Overpayment, "refund-order-123")
    .await?;
println!("{} {}", refund.withdrawal_id(), refund.amount());

let current = paymos.refunds().get(refund.withdrawal_id()).await?;
let page = paymos.refunds().list(&RefundListParams {
    invoice_id: Some(current.invoice_id().to_owned()),
    created_from: Some("2026-10-01T00:00:00Z".to_owned()),
    limit: Some(100),
    ..RefundListParams::default()
}).await?;
// Pass page.next_cursor as cursor to read the next page with the same filters.
# let _ = page;
# Ok(())
# }
```

Rückerstattungen erfordern einen Payment-Schlüssel. `Full` erstattet die verbleibende Zahlung; `Overpayment` erstattet den verbleibenden Überschuss. Der Server berechnet den Betrag und wählt den Absender der ersten Einzahlung als Empfänger aus. Eine Zahlung von 120 auf eine Bestellung über 100 erstattet 20 im Modus `Overpayment` oder 120 im Modus `Full`. Nach Abschluss der Überzahlungs-Rückerstattung liefert eine neue volle Rückerstattung 100.

`create` sendet nur `invoice_id`, `mode` und `external_order_id`. Behalten Sie nach einem unklaren Ergebnis denselben Schlüssel und Modus bei: Eine neue Anfrage liefert 201, ein Replay liefert 200 mit der bestehenden Rückerstattung, und ein Moduswechsel unter demselben Schlüssel liefert einen strukturierten 409-Fehler. Rückerstattungsantworten bieten schreibgeschützte Accessoren und bewahren Beträge als Dezimalzeichenketten. `list` unterstützt `invoice_id`, wiederholtes `status`, RFC-3339-Filter `created_from`/`created_to`, `cursor` und `limit` im Projekt- und Umgebungsbereich der Zugangsdaten. Für den Abschluss in der Sandbox rufen Sie `paymos.refunds().simulate_completion(refund.withdrawal_id())` auf.

## Zahlungskanäle

Ein Kanal ist ein wiederverwendbarer Satz von Einzahlungsadressen für genau einen Zahler. Erstellen Sie ihn, lesen Sie seine Netzwerke aus und rufen Sie anschließend regelmäßig den Feed bestätigter Einzahlungen ab, wobei Sie den zurückgegebenen Cursor speichern.

```rust,no_run
# use paymos::{CreatePaymentChannelRequest, PaymentChannelDeposit, PaymentChannelDepositFeedParams, PaymosClient};
# fn credit_deposit(_deposit: &PaymentChannelDeposit) {}
# async fn example(paymos: PaymosClient, saved_cursor: Option<String>) -> Result<(), paymos::Error> {
let channel = paymos
    .payment_channels()
    .create(&CreatePaymentChannelRequest {
        project_id: "prj_xxxxxxxxxxxx".to_owned(),
        external_id: "customer_42".to_owned(),
    })
    .await?;

for rail in &channel.networks {
    println!("{} {} {:?}", rail.network, rail.status, rail.address);
}

let feed = paymos
    .payment_channel_deposits()
    .read(&PaymentChannelDepositFeedParams {
        cursor: saved_cursor,
        limit: Some(100),
        ..PaymentChannelDepositFeedParams::default()
    })
    .await?;

for deposit in &feed.items {
    credit_deposit(deposit); // one credit per deposit.id, shared with the webhook
}

// Persist this and pass it back as `cursor` on the next poll.
let next_cursor: String = feed.next_cursor;
# let _ = next_cursor;
# Ok(())
# }
```

Vier Punkte, über die man stolpert, wenn man annimmt statt nachliest:

- Das Wiederholen derselben `external_id` liefert **denselben** Kanal zurück — Status `200` statt `201`, und beide Antworten enthalten einen Kanal. Rufen Sie die Methode bei jedem Checkout auf; eine Wiederholung ist weder ein Duplikat noch ein Fehler.
- Die `address` eines Netzwerks bleibt `None`, **bis die Bereitstellung dieses Netzwerks abgeschlossen ist**, und ändert sich danach nie wieder. `None` bedeutet „noch nicht bereit“, nicht „keine Adresse“ — bieten Sie dem Zahler nur die Netzwerke an, die bereits eine Adresse haben.
- `minimum_deposit: None` bedeutet „derzeit kann kein Mindestbetrag angegeben werden“, nicht „kein Mindestbetrag“. Wer `None` als Null interpretiert, akzeptiert Einzahlungen unterhalb des aktuellen Minimums, die nie gutgeschrieben werden.
- `next_cursor` ist ein gewöhnlicher `String` und **niemals** leer, nicht einmal auf einer Seite ohne Einträge. Speichern Sie ihn und setzen Sie beim nächsten Abruf dort fort. Iterieren Sie nicht bis zu einem leeren Wert wie beim Rechnungs-Pager: Eine solche Schleife läuft entweder endlos weiter oder bricht schlimmer noch auf der ersten ruhigen Seite ab und lässt den Abgleich unbemerkt zurückfallen. `confirmed_from` ist nur die Untergrenze für den allerersten Abruf — danach übernimmt der gespeicherte Cursor die Fortsetzung.

## 401 und 403 sind unterschiedliche Probleme

Ein **401** bedeutet, dass die Zugangsdaten fehlen, fehlerhaft formatiert sind oder nicht verifiziert werden können — korrigieren Sie den Schlüssel oder die Systemuhr für die Signierung und brechen Sie weitere Wiederholungen ab.

Ein **403** bedeutet, dass der Schlüssel akzeptiert wurde, aber etwas anderes die Anfrage abgelehnt hat. Dahinter verbergen sich zwei völlig verschiedene Situationen:

- **falscher Schlüsseltyp für diesen Aufruf** — `payout_key_required`, `payment_key_required`, `forbidden`;
- **der Schlüssel stimmt, aber der Konto- oder Projektstatus lehnt ab** — `whitelist_required`, `merchant_suspended`, `widget_inactive`, `terminal_not_enabled`, `not_sandbox`.

Wenn ein Kunde eine Auszahlungsadresse eingibt, die noch nicht auf der Whitelist steht, liegt der zweite Fall vor: Mit Ihren Zugangsdaten ist alles in Ordnung, und deswegen den Bereitschaftsdienst zu alarmieren wäre der falsche Schritt. Werten Sie immer zuerst den Fehler-`code` aus, bevor Sie Maßnahmen einleiten.

`ApiErrorKind::Permission` ist eine eigene Variante getrennt von `ApiErrorKind::Authentication`. Das Enum ist `#[non_exhaustive]`, sodass das Hinzufügen kein bestehendes `match` bricht.

## Fehler und Wiederholungsversuche

```rust,no_run
# use paymos::{ApiErrorKind, Error, InvoiceListParams, PaymosClient};
# async fn example(paymos: PaymosClient) {
match paymos.invoices().list(&InvoiceListParams::default()).await {
    Ok(page) => println!("{} invoices", page.items.len()),
    Err(Error::Api(error)) if error.kind == ApiErrorKind::RateLimit => {
        eprintln!("rate limited; retry-after = {:?}", error.retry_after);
    }
    Err(error) => eprintln!("{error}"),
}
# }
```

Der Client wiederholt Transportfehler und 5xx-Antworten ausschließlich bei idempotenten Methoden. HTTP 429 kann auch ein POST wiederholen, weil die API die Anfrage noch vor der Verarbeitung abgelehnt hat. `Retry-After` wird berücksichtigt. Eine schreibende Anfrage wird nach einem unklaren Transportfehler oder generischen Serverfehler niemals wiederholt.

## Webhook verifizieren

```rust,no_run
# use paymos::{Invoice, WebhookEvent, WebhookVerifier};
# fn example(signature: &str, raw_body: &[u8]) -> Result<(), paymos::WebhookError> {
let verifier = WebhookVerifier::new(
    std::env::var("PAYMOS_WEBHOOK_SECRET").expect("PAYMOS_WEBHOOK_SECRET is required"),
)?;

let event: WebhookEvent<Invoice> = verifier.construct_event(signature, raw_body)?;
println!("{} {}", event.event_id, event.event_type);
# Ok(())
# }
```

Übergeben Sie die exakten Request-Bytes noch vor dem JSON-Parsing. API-Anfragesignaturen nutzen Base64-HMAC-SHA256 über die kanonische Anfrage; Webhook-Signaturen nutzen kleingeschriebenes Hex-HMAC-SHA256 über `{timestamp}.{raw_body}`. Sie unterscheiden sich bewusst.

### Einzahlungs-Events für Zahlungskanäle

Alle drei `payment_channel.deposit.*`-Events enthalten ein vollständiges `PaymentChannelDeposit` als Nutzlast — übergeben Sie es direkt als Typparameter:

```rust,no_run
# use paymos::{PaymentChannelDeposit, WebhookEvent, WebhookVerifier};
# fn credit_deposit(_deposit: &PaymentChannelDeposit) {}
# fn example(signature: &str, raw_body: &[u8]) -> Result<(), paymos::WebhookError> {
# let verifier = WebhookVerifier::new("whsec_x")?;
let event: WebhookEvent<PaymentChannelDeposit> = verifier.construct_event(signature, raw_body)?;

if event.event_type == "payment_channel.deposit.confirmed" && event.data.is_final {
    credit_deposit(&event.data); // once per event.data.id, shared with the feed
}
# Ok(())
# }
```

Sowohl der Feed als auch der Einzahlungs-Webhook melden dieselben Einzahlungen; daher laufen beide über eine einzige `credit_deposit`-Funktion, die über die eigene `id` der Einzahlung (`pcd_...`) dedupliziert wird. Prüfen Sie `project_id` und `is_test` gegen Ihre Konfiguration, fügen Sie anschließend innerhalb einer Datenbanktransaktion `id` in eine Tabelle ein, in der es der Primärschlüssel ist (`INSERT ... ON CONFLICT (deposit_id) DO NOTHING` in PostgreSQL), und addieren Sie `net` nur dann zum Guthaben des Zahlers, wenn das `INSERT` tatsächlich eine Zeile angelegt hat. Eine zweite Zustellung, die Kopie eines zweiten Endpunkts oder eine erneut gelesene Feed-Seite fügen dann nichts ein.

`event.event_id` identifiziert eine einzelne Zustellung, keine Zahlung. Paymos erzeugt für jeden abonnierten Webhook-Endpunkt ein eigenes Event mit eigener `event_id`, und jedes spätere Event zu derselben Rechnung oder Einzahlung erhält ebenfalls eine eigene `event_id`. Speichern Sie `event_id`, um erneut zugestellte Requests zu überspringen, verknüpfen Sie Guthaben und Auftragsabwicklung jedoch an die fachliche Identität: die Rechnung/Bestellung bei Rechnungs-Events und die Einzahlungs-`id` bei Einzahlungs-Events.

**`confirming` und `reorged` sind rein hinweisend und können außerhalb der Reihenfolge eintreffen.** Ein `confirming` kann nach dem `confirmed` derselben Einzahlung ankommen, und ein `reorged` kann durch ein späteres `confirmed` abgelöst werden. Schreiben Sie Beträge ausschließlich bei `payment_channel.deposit.confirmed` mit `is_final == true` gut und lassen Sie niemals zu, dass ein hinweisendes Event eine bereits als bestätigt bekannte Einzahlung zurücksetzt. Eine Gutschrift schon bei `confirming` gibt Waren für Mittel frei, die ein Reorg noch zurückrollen kann.

## Release-Integrität

Jedes Release wird aus einem unveränderlichen Tag `vMAJOR.MINOR.PATCH` in [`Paymos-labs/rust-sdk`](https://github.com/Paymos-labs/rust-sdk) erstellt. Die Crate-Version und der User-Agent `paymos-rust/<version>` stammen aus demselben Release-Plan. Der vollständige sprachneutrale Konformitätsvertrag ist in `conformance/contract.json` enthalten und wird durch die Testsuite ausgeführt.

- Dokumentation: [paymos.io/de/docs/server-sdks](https://paymos.io/de/docs/server-sdks)
- API-Referenz: [docs.rs/paymos](https://docs.rs/paymos)
- Sicherheitsmeldungen: [security@paymos.io](mailto:security@paymos.io)

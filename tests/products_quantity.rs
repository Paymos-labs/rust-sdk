//! Product quantities outside the server's int32 range are refused before any request.
use paymos::{CreateInvoiceRequest, Error, InvoiceProduct, PaymosClient};

fn request(quantity: u32) -> CreateInvoiceRequest {
    CreateInvoiceRequest {
        project_id: "prj_test".to_owned(),
        amount: "10".to_owned(),
        currency: "USD".to_owned(),
        external_order_id: "order-1".to_owned(),
        network: None,
        customer_fee_percent: None,
        client_id: None,
        products: Some(vec![InvoiceProduct {
            title: "Mug".to_owned(),
            description: None,
            quantity,
            unit_amount: "10".to_owned(),
        }]),
    }
}

fn unreachable_client() -> PaymosClient {
    PaymosClient::builder("pk_test", "sk_test")
        .base_url("http://127.0.0.1:1")
        .max_retries(0)
        .build()
        .unwrap()
}

#[tokio::test]
async fn product_quantity_outside_int32_range_is_rejected_before_http() {
    let client = unreachable_client();
    for quantity in [0, 2_147_483_648, u32::MAX] {
        assert!(
            matches!(
                client.invoices().create(&request(quantity)).await,
                Err(Error::InvalidArgument(_))
            ),
            "quantity {quantity} must be refused before the request"
        );
    }
}

#[tokio::test]
async fn product_quantity_inside_int32_range_reaches_the_transport() {
    let client = unreachable_client();
    for quantity in [1, 2_147_483_647] {
        assert!(
            !matches!(
                client.invoices().create(&request(quantity)).await,
                Err(Error::InvalidArgument(_))
            ),
            "quantity {quantity} must be sent"
        );
    }
}

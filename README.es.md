# SDK de Paymos para Rust

[English](README.md) | [简体中文](README.zh-CN.md) | [Русский](README.ru.md) | **Español** | [Deutsch](README.de.md) | [Türkçe](README.tr.md)

Cliente asíncrono oficial de Rust para la [Paymos Merchant API](https://paymos.io/es/docs). Ofrece tipos estrictos para facturas, retiros, reembolsos, saldos, carteras estáticas por cliente y su flujo de depósitos confirmados, junto con paginación por cursor, errores estructurados, firma automática de solicitudes, reintentos seguros y verificación de webhooks sobre el cuerpo sin procesar.

[![Ver vídeo: inicio rápido de la API de Paymos en 10 minutos — del entorno sandbox a webhooks firmados](https://i.ytimg.com/vi/aHQfHszuRBo/maxresdefault.jpg)](https://www.youtube.com/watch?v=aHQfHszuRBo)

> **Recorrido en vídeo (1:22, subtítulos en 6 idiomas):** [Ver en YouTube](https://www.youtube.com/watch?v=aHQfHszuRBo)

## Requisitos

- Rust 1.86 o posterior;
- runtime de Tokio;
- una clave de API de Paymos (Payment o Payout) en el servidor.

Nunca expongas un secreto de API en JavaScript de navegador, un binario móvil, una URL o un registro de logs.

## Instalación

```bash
cargo add paymos
```

## Crear una factura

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

Los importes siempre se pasan y se devuelven como `String` decimal con punto; no los conviertas mediante punto flotante binario.

### Líneas de producto (`products[]`)

Pasa `products: Some(vec![...])` (`1..=50` elementos `paymos::InvoiceProduct`) para mostrar el detalle de la compra en el checkout alojado, o `products: None` para una factura compatible solo con importe (`amount-only`). Cada `InvoiceProduct` requiere `title` (<= 200 valores escalares Unicode), `quantity` entero positivo `u32` (`1..=2_147_483_647`) y `unit_amount` como `String` decimal (en la divisa de la factura); el campo opcional `description` (texto plano, <= 2000 valores escalares) es `Option<String>` y se omite en la transmisión cuando es `None`.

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

- **`amount` autoritativo:** `amount` es el total exacto del pedido y nunca se recalcula a partir de `sum(quantity * unit_amount)`.
- **Repetición del primer éxito:** la primera creación exitosa congela `order.products` en la factura. Repetir el mismo `external_order_id` con `(amount, currency, network)` sin cambios devuelve HTTP 200 con el `Invoice` y `order.products` originales, incluso si `products` ha cambiado; modificar `(amount, currency, network)` devuelve `Error::Api` con HTTP `409` (`invoice_idempotency_conflict`). Las facturas heredadas y `amount-only` devuelven `order.products == None`.
- **Webhooks:** los webhooks de factura firmados omiten `products`.

### Actualización de `1.x` a `2.0.0` (cambio incompatible)

`paymos` `2.0.0` (`SDK_VERSION = "2.0.0"`) añade `pub products: Option<Vec<InvoiceProduct>>` a `CreateInvoiceRequest` y `Order`. Como `CreateInvoiceRequest` y `Order` tienen campos públicos y no implementan `Default`, esto supone un cambio incompatible a nivel de código fuente para literales de struct y patrones exhaustivos:

- Añade `products: None` a los literales existentes de `CreateInvoiceRequest { ... }` para conservar exactamente el mismo comportamiento compatible de solicitudes `amount-only`.
- Añade `products` (o `..`) al construir o hacer pattern matching sobre `paymos::Order`.
- Los clientes `1.x` existentes siguen siendo compatibles a nivel de protocolo con el servidor para facturas `amount-only`.

## Paginación por cursor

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

El paginador se detiene al alcanzar el límite de páginas configurado y rechaza cualquier cursor devuelto más de una vez.

## Catálogo, tipos de cambio y métodos de pago

```rust,no_run
# use paymos::{PaymosClient, RatesParams};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// Catálogo público de activos y redes — GET /v1/catalog (sin clave API ni cabeceras HMAC)
let catalog = paymos.catalog().get().await?;

// Tipos de cambio — GET /v1/rates (clave Payment pk_ o Payout rk_)
let rates = paymos
    .rates()
    .get(&RatesParams {
        currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
        fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
    })
    .await?;

// Métodos de pago del proyecto y payment_window_seconds — GET /v1/projects/{project_id}/payment-methods (clave pk_)
let methods = paymos.projects().payment_methods("prj_xxxxxxxxxxxx").await?;
println!("{}s, {} methods", methods.payment_window_seconds, methods.items.len());
# let _ = (catalog, rates);
# Ok(())
# }
```

## Retiros, estimación de comisión e idempotencia

Usa una clave Payout (`rk_test_...` o `rk_live_...`) para consultar redes disponibles, mínimos, comisiones y la estimación `warm`/`cold` antes de crear un retiro:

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
        max_fee: Some("2.00".to_owned()), // límite máximo de comisión opcional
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

// Los elementos de withdrawals().list() incluyen tx_hash y explorer_url opcionales al difundirse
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

Pasar `max_fee` rechaza el retiro con `409 withdrawal_fee_exceeded` (`err.actual_fee`, `err.max_fee`) si la comisión real supera ese tope. `withdrawals().create()` valida estrictamente los parámetros al reintentar: repetir el mismo `external_order_id` con parámetros idénticos devuelve HTTP `200` con `Idempotent-Replayed: true`, mientras que cambiar parámetros devuelve `Error::Api` (`409 withdrawal_idempotency_conflict`) con `err.existing_withdrawal_id` y `err.conflicting_fields`.

## Reembolsos de facturas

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

Los reembolsos requieren una clave Payment. `Full` devuelve el pago restante; `Overpayment` devuelve el excedente restante. El servidor calcula el importe y selecciona como destinatario al remitente del primer depósito. Un pago de 120 sobre un pedido de 100 devuelve 20 en modo `Overpayment`, o 120 en modo `Full`. Una vez completado el sobrepago, un nuevo reembolso completo devuelve 100.

`create` envía únicamente `invoice_id`, `mode` y `external_order_id`. Mantén la misma clave y el mismo modo tras un resultado incierto: una solicitud nueva devuelve 201, una repetición devuelve 200 con el reembolso existente y cambiar el modo con esa clave devuelve un error 409 estructurado. Las respuestas de reembolso exponen accesores de solo lectura y conservan los importes como cadenas decimales. `list` admite `invoice_id`, `status` repetible, `created_from`/`created_to` en RFC 3339, `cursor` y `limit` dentro del ámbito de proyecto y entorno de la credencial. Para completar un reembolso en sandbox, llama a `paymos.refunds().simulate_completion(refund.withdrawal_id())`.

## Canales de pago

Un canal es el conjunto reutilizable de direcciones de depósito de un pagador. Créalo, lee sus redes y luego consulta periódicamente el flujo de depósitos confirmados guardando el cursor devuelto.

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

Cuatro detalles que suelen causar problemas si se hacen suposiciones:

- Repetir el mismo `external_id` devuelve el **mismo** canal — `200` en lugar de `201`, y ambos cuerpos representan un canal. Llámalo en cada checkout; una repetición no es un duplicado ni un error.
- El campo `address` de una red es `None` **hasta que esa red termina su aprovisionamiento**, y nunca cambia una vez que aparece. `None` significa «todavía no», no «sin dirección»: ofrece al pagador únicamente las redes que ya disponen de dirección.
- `minimum_deposit: None` significa «no podemos cotizar un mínimo en este momento», no «no hay mínimo». Tratar `None` como cero hace que un comercio acepte un depósito por debajo del mínimo vigente que nunca se acreditará.
- `next_cursor` es un `String` plano y **nunca** está vacío, ni siquiera en una página sin elementos. Guárdalo y reanuda desde ahí. No iteres hasta que esté vacío como termina el paginador de facturas: ese bucle o gira infinitamente o, peor aún, se detiene en la primera página vacía dejando la conciliación del comercio retrasada en silencio. `confirmed_from` solo es el límite inferior de la primera consulta; a partir de entonces, el cursor almacenado es el mecanismo de reanudación.

## 401 y 403 son problemas distintos

Un **401** significa que la credencial falta, tiene formato incorrecto o no se puede verificar: corrige la clave o el reloj de firma y deja de reintentar.

Un **403** significa que la credencial fue aceptada y otra regla rechazó la solicitud. Cubre dos situaciones muy distintas:

- **la clave no corresponde a esta llamada** — `payout_key_required`, `payment_key_required`, `forbidden`;
- **la clave es correcta, pero el estado de la cuenta o del proyecto no lo permite** — `whitelist_required`, `merchant_suspended`, `widget_inactive`, `terminal_not_enabled`, `not_sandbox`.

Un cliente que introduce una dirección de retiro que aún no está en la lista blanca pertenece al segundo caso: tus credenciales no tienen ningún fallo, y avisar al ingeniero de guardia por ellas es un error. Evalúa siempre el `code` del error antes de decidir qué hacer.

`ApiErrorKind::Permission` es una variante independiente de `ApiErrorKind::Authentication`. El enum lleva `#[non_exhaustive]`, por lo que añadirla no rompe ningún `match` existente.

## Errores y reintentos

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

El cliente reintenta errores de transporte y respuestas 5xx únicamente para métodos idempotentes. HTTP 429 también puede reintentar un POST porque la API lo rechazó antes de procesarlo. Se respeta `Retry-After`. Una solicitud mutante nunca se repite tras un fallo ambiguo de transporte o un error genérico del servidor.

## Verificar un webhook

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

Pasa los bytes exactos de la solicitud antes de analizar el JSON. Las firmas de solicitudes a la API usan HMAC-SHA256 en base64 sobre la solicitud canónica; las firmas de webhook usan HMAC-SHA256 en hexadecimal en minúsculas sobre `{timestamp}.{raw_body}`. Son intencionadamente distintas.

### Eventos de depósito de canal de pago

Los tres eventos `payment_channel.deposit.*` llevan un `PaymentChannelDeposit` completo como carga útil, así que pásalo como parámetro de tipo:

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

El flujo de depósitos y el webhook de depósitos informan sobre los mismos depósitos, por lo que ambos pasan por una única función `credit_deposit` identificada por el `id` propio del depósito (`pcd_...`). Comprueba `project_id` e `is_test` frente a tu configuración; después, dentro de una misma transacción de base de datos, inserta `id` en una tabla donde sea la clave primaria (`INSERT ... ON CONFLICT (deposit_id) DO NOTHING` en PostgreSQL) y suma `net` al saldo del pagador únicamente cuando esa inserción haya añadido una fila. De ese modo, una segunda entrega, la copia de un segundo endpoint o una página releída del flujo no insertan nada.

`event.event_id` identifica una entrega, no un pago. Paymos crea un evento distinto, con su propio `event_id`, para cada endpoint de webhook suscrito al evento, y cada evento posterior sobre la misma factura o depósito también tiene su propio `event_id`. Almacena `event_id` para omitir solicitudes reentregadas, pero vincula los fondos y la entrega del pedido a la identidad de negocio: la factura/pedido para eventos de factura y el `id` del depósito para eventos de depósito.

**`confirming` y `reorged` son informativos y pueden llegar desordenados.** Un `confirming` puede aterrizar después de `confirmed` para el mismo depósito, y un `reorged` puede quedar sustituido por un `confirmed` posterior. Acredita únicamente al recibir `payment_channel.deposit.confirmed` con `is_final` en `true`, y nunca permitas que un evento informativo haga retroceder un depósito que ya sabes confirmado. Acreditar en `confirming` libera bienes frente a fondos que una reorganización de cadena (reorg) aún puede revertir.

## Integridad de los lanzamientos

Cada lanzamiento se compila a partir de una etiqueta inmutable `vMAJOR.MINOR.PATCH` en [`Paymos-labs/rust-sdk`](https://github.com/Paymos-labs/rust-sdk). La versión del crate y el agente de usuario `paymos-rust/<version>` proceden del mismo plan de lanzamiento. El contrato completo de conformidad independiente del lenguaje se distribuye en `conformance/contract.json` y se ejecuta en la suite de pruebas.

- Documentación: [paymos.io/es/docs/server-sdks](https://paymos.io/es/docs/server-sdks)
- Referencia de API: [docs.rs/paymos](https://docs.rs/paymos)
- Reportes de seguridad: [security@paymos.io](mailto:security@paymos.io)

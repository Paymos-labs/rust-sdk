# Paymos Rust SDK

[English](README.md) | [简体中文](README.zh-CN.md) | **Русский** | [Español](README.es.md) | [Deutsch](README.de.md) | [Türkçe](README.tr.md)

Официальный асинхронный Rust-клиент для [Paymos Merchant API](https://paymos.io/ru/docs). Включает типизированные счета, выводы, возвраты, балансы, статические кошельки для клиентов и ленту подтверждённых депозитов, а также пагинацию по курсору, структурированные ошибки, автоматическую подпись запросов, безопасные повторы и проверку подписи вебхуков по сырому телу запроса.

[![Видео: быстрый старт с Paymos API за 10 минут — от песочницы до подписанных вебхуков](https://i.ytimg.com/vi/aHQfHszuRBo/maxresdefault.jpg)](https://www.youtube.com/watch?v=aHQfHszuRBo)

> **Видеообзор (1:22, субтитры на 6 языках):** [Смотреть на YouTube](https://www.youtube.com/watch?v=aHQfHszuRBo)

## Требования

- Rust 1.86 или новее;
- среда выполнения Tokio;
- серверный API-ключ Paymos (`Payment` или `Payout`).

Никогда не помещайте секретный ключ API в браузерный JavaScript, мобильный бинарник, URL или логи.

## Установка

```bash
cargo add paymos
```

## Создание счёта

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

Суммы всегда передаются и возвращаются как десятичная строка `String` с точкой — не переводите их в двоичные числа с плавающей точкой.

### Позиции товаров (`products[]`)

Передайте `products: Some(vec![...])` (`1..=50` элементов `paymos::InvoiceProduct`), чтобы показать состав заказа на странице оплаты, или оставьте `products: None` для совместимого счёта только с суммой (`amount-only`). Для каждого `InvoiceProduct` обязательны `title` (не больше 200 скалярных значений Unicode), положительное `u32`-значение `quantity` (`1..=2_147_483_647`) и десятичная строка `String` в `unit_amount` (в валюте счёта). Необязательное поле `description` (обычный текст, не больше 2000 скаляров) имеет тип `Option<String>` и при `None` в запрос не попадает.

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

- **Итоговая сумма берётся из `amount`:** `amount` задаёт точную сумму заказа и никогда не пересчитывается из `sum(quantity * unit_amount)`.
- **Повтор после первого успешного создания:** первый успешный вызов `create` фиксирует `order.products` на счёте. Повторный запрос с тем же `external_order_id` и неизменными `(amount, currency, network)` вернёт HTTP 200 с исходными `Invoice` и `order.products`, даже если список `products` поменялся. Если изменить `(amount, currency, network)`, клиент вернёт `Error::Api` с HTTP `409` (`invoice_idempotency_conflict`). Старые счета и счета `amount-only` возвращают `order.products == None`.
- **Вебхуки:** подписанные вебхуки по счетам не содержат поле `products`.

### Обновление с `1.x` до `2.0.0` (несовместимое изменение)

В `paymos` `2.0.0` (`SDK_VERSION = "2.0.0"`) добавлено поле `pub products: Option<Vec<InvoiceProduct>>` в `CreateInvoiceRequest` и `Order`. Поскольку у обеих структур публичные поля и не реализован трейт `Default`, это ломает существующие литералы структур и исчерпывающее сопоставление с образцом:

- Добавьте `products: None` в существующие литералы `CreateInvoiceRequest { ... }`, чтобы сохранить прежнее поведение запросов `amount-only`.
- Добавьте `products` (или `..`) при конструировании и сопоставлении `paymos::Order`.
- Действующие клиенты `1.x` сохраняют сетевую совместимость с сервером для счетов `amount-only`.

## Пагинация по курсору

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

Пейджер останавливается на заданном лимите страниц и отклоняет любой курсор, который вернулся повторно.

## Каталог, курсы и методы оплаты

```rust,no_run
# use paymos::{PaymosClient, RatesParams};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// Публичный каталог активов и сетей — GET /v1/catalog (без API-ключа и HMAC-заголовков)
let catalog = paymos.catalog().get().await?;

// Актуальные курсы — GET /v1/rates (ключ pk_ или rk_)
let rates = paymos
    .rates()
    .get(&RatesParams {
        currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
        fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
    })
    .await?;

// Методы оплаты проекта и payment_window_seconds — GET /v1/projects/{project_id}/payment-methods (ключ pk_)
let methods = paymos.projects().payment_methods("prj_xxxxxxxxxxxx").await?;
println!("{}s, {} methods", methods.payment_window_seconds, methods.items.len());
# let _ = (catalog, rates);
# Ok(())
# }
```

## Выводы, оценка комиссии и идемпотентность

С ключом выплат (`rk_test_...` или `rk_live_...`) проверьте доступные сети, минимумы, комиссии и оценку адреса (`warm`/`cold`) до создания вывода:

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
        max_fee: Some("2.00".to_owned()), // необязательный потолок комиссии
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

// После отправки транзакции элементы списка содержат tx_hash и explorer_url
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

Поле `max_fee` отклонит вывод с кодом `409 withdrawal_fee_exceeded` (`err.actual_fee`, `err.max_fee`), если текущая комиссия сети превысит заданный предел. В `withdrawals().create()` при повторе действует строгая проверка параметров: тот же `external_order_id` с прежними параметрами вернёт HTTP `200` и заголовок `Idempotent-Replayed: true`, а изменённые параметры вернут `Error::Api` (`409 withdrawal_idempotency_conflict`) с `err.existing_withdrawal_id` и `err.conflicting_fields`.

## Возвраты по счетам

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

Для возвратов нужен `Payment`-ключ. `Full` возвращает весь оставшийся платёж, а `Overpayment` — всю оставшуюся переплату. Сервер сам вычисляет сумму и выбирает получателем адрес первого отправителя. Если по заказу на 100 пришло 120, режим `Overpayment` вернёт 20, а `Full` — 120. Когда возврат переплаты завершится, следующий полный возврат вернёт 100.

Метод `create` отправляет только `invoice_id`, `mode` и `external_order_id`. Повторяя запрос с неясным исходом, сохраняйте прежний ключ идемпотентности и режим: новый запрос вернёт 201, повтор — 200 с тем же возвратом, а смена режима под тем же ключом вернёт структурированную ошибку 409. Ответы возврата предоставляют геттеры только для чтения и сохраняют суммы как десятичные строки. В `list` поддерживаются фильтры `invoice_id`, повторяемый `status`, метки времени RFC 3339 `created_from`/`created_to`, `cursor` и `limit` в проекте и среде вашего ключа. Чтобы завершить возврат в песочнице, вызовите `paymos.refunds().simulate_completion(refund.withdrawal_id())`.

## Платёжные каналы

Платёжный канал — набор постоянных адресов для пополнения, закреплённый за одним плательщиком. Создайте канал, прочитайте доступные сети, затем опрашивайте ленту подтверждённых депозитов и сохраняйте возвращённый курсор.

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

Четыре детали, на которых легко ошибиться, если гадать:

- Повторный вызов с тем же `external_id` возвращает **тот же** канал — код `200` вместо `201`, а в теле в обоих случаях лежит канал. Вызывайте метод при каждом чекауте: повтор не плодит дублей и не считается ошибкой.
- Поле `address` у сети остаётся `None`, **пока адрес для неё не выделен**, и после появления уже не меняется. `None` означает «ещё не готов», а не «адреса нет» — показывайте плательщику только те сети, у которых адрес уже есть.
- `minimum_deposit: None` означает «сейчас невозможно рассчитать минимальный депозит», а не «минимума нет». Если принять `None` за ноль, плательщик отправит сумму ниже актуального порога, и такой депозит не зачислится.
- `next_cursor` — обычная строка `String`, и она **никогда** не бывает пустой, даже на пустой странице. Сохраняйте её и продолжайте с неё при следующем опросе. Не крутите цикл до пустого значения, как это делает пейджер счетов: лента бесконечна, поэтому такой цикл либо повиснет навсегда, либо остановится на первой пустой странице и незаметно оставит сверку позади. `confirmed_from` задаёт нижнюю границу только для самого первого запроса, а дальше продолжение всегда идёт по сохранённому курсору.

## 401 и 403 — разные проблемы

**401** означает, что учётные данные отсутствуют, повреждены или не проходят проверку подписи — проверьте ключ или синхронизацию часов и остановите повторы.

**403** означает, что ключ принят, но в операции отказано по другой причине. Сюда попадают две принципиально разные ситуации:

- **для этого вызова нужен другой тип ключа** — `payout_key_required`, `payment_key_required`, `forbidden`;
- **с ключом всё в порядке, но состояние аккаунта или проекта запрещает запрос** — `whitelist_required`, `merchant_suspended`, `widget_inactive`, `terminal_not_enabled`, `not_sandbox`.

Если клиент указал адрес вывода, которого ещё нет в белом списке, — это второй случай: с вашими ключами всё нормально, и будить дежурного инженера из-за учётных данных незачем. Перед тем как реагировать на ошибку, всегда проверяйте поле `code`.

`ApiErrorKind::Permission` — отдельный вариант перечисления, отличный от `ApiErrorKind::Authentication`. Само перечисление помечено `#[non_exhaustive]`, поэтому его добавление не ломает существующие блоки `match`.

## Ошибки и повторы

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

Клиент повторяет транспортные ошибки и ответы 5xx только для идемпотентных HTTP-методов. На HTTP 429 может повторяться и POST, так как API отклонил запрос до обработки. Заголовок `Retry-After` учитывается. Изменяющие запросы никогда не повторяются автоматически после неоднозначного сбоя сети или общей ошибки сервера.

## Проверка вебхука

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

Передавайте точные исходные байты запроса до разбора JSON. Подписи API-запросов используют Base64 HMAC-SHA256 от канонического запроса, а подписи вебхуков — строчный hex HMAC-SHA256 от `{timestamp}.{raw_body}`. Эти схемы различаются намеренно.

### События по депозитам платёжных каналов

Все три события `payment_channel.deposit.*` содержат полный объект `PaymentChannelDeposit` в полезной нагрузке — просто укажите его параметром типа:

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

Лента депозитов и вебхуки по депозитам сообщают об одних и тех же поступлениях, поэтому оба потока должны приходить в один обработчик `credit_deposit` с дедупликацией по собственному `id` депозита (`pcd_...`). Сверьте `project_id` и `is_test` со своей конфигурацией, затем в одной транзакции БД вставьте `id` в таблицу, где он служит первичным ключом (`INSERT ... ON CONFLICT (deposit_id) DO NOTHING` в PostgreSQL), и прибавляйте `net` к балансу плательщика только если вставка добавила строку. Тогда повторная доставка, копия для другого эндпоинта или повторно прочитанная страница ленты ничего не изменят.

`event.event_id` обозначает конкретную доставку, а не платёж. Paymos создаёт отдельное событие со своим `event_id` для каждого подписанного вебхук-эндпоинта, и каждое следующее событие по тому же счёту или депозиту тоже получает новый `event_id`. Сохраняйте `event_id`, чтобы пропускать повторно доставленные запросы, но привязывайте зачисление средств и выдачу заказа к бизнес-идентификатору: счёту/заказу для событий по счетам и `id` депозита для событий по депозитам.

**`confirming` и `reorged` носят информационный характер и могут приходить не по порядку.** `confirming` способен дойти уже после `confirmed` по тому же депозиту, а за `reorged` может прийти более поздний `confirmed`. Зачисляйте средства только по `payment_channel.deposit.confirmed` с `is_final == true` и не позволяйте информационным событиям откатывать статус уже подтверждённого депозита. Если выдать товар по `confirming`, реорганизация цепи (reorg) ещё может отменить перевод.

## Целостность релизов

Каждый релиз собирается из неизменяемого тега `vMAJOR.MINOR.PATCH` в [`Paymos-labs/rust-sdk`](https://github.com/Paymos-labs/rust-sdk). Версия крейта и заголовок `paymos-rust/<version>` в User-Agent выставляются из одного плана релиза. Полный межъязыковой контракт соответствия поставляется в `conformance/contract.json` и проверяется набором тестов.

- Документация: [paymos.io/ru/docs/server-sdks](https://paymos.io/ru/docs/server-sdks)
- Справочник API: [docs.rs/paymos](https://docs.rs/paymos)
- Сообщения об уязвимостях: [security@paymos.io](mailto:security@paymos.io)

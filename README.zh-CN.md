# Paymos Rust SDK — Rust 异步稳定币支付 API 客户端

[English](README.md) | **简体中文** | [Русский](README.ru.md) | [Español](README.es.md) | [Deutsch](README.de.md) | [Türkçe](README.tr.md)

[Paymos 商户 API](https://paymos.io/zh-hans/docs) 的官方异步 Rust 客户端。提供强类型的账单、提现、退款、余额、客户专属静态钱包与已确认充值记录流，以及游标分页、结构化错误、自动 HMAC-SHA256 请求签名、安全重试和原始请求体 Webhook 签名验证。

[![观看视频：10 分钟上手 Paymos API — 从沙盒到签名 Webhook](https://i.ytimg.com/vi/aHQfHszuRBo/maxresdefault.jpg)](https://www.youtube.com/watch?v=aHQfHszuRBo)

> **视频演示（1:22，含 6 种语言字幕）：** [在 YouTube 上观看](https://www.youtube.com/watch?v=aHQfHszuRBo)

## 环境要求

- Rust 1.86 及以上版本；
- Tokio 异步运行时；
- 服务端使用的 Paymos `Payment` 或 `Payout` API 密钥。

切勿在浏览器 JavaScript、移动端二进制包、URL 或日志中暴露 API Secret。

## 安装

```bash
cargo add paymos
```

## 创建账单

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

所有金额一律以小数点十进制 `String` 传入和返回，请勿通过二进制浮点数转换。

### 商品明细项（`products[]`）

传入 `products: Some(vec![...])`（`1..=50` 个 `paymos::InvoiceProduct` 条目）可在托管收银台展示购买明细；传入 `products: None` 则以兼容的纯金额（`amount-only`）账单模式创建。每个 `InvoiceProduct` 必须包含 `title`（不超过 200 个 Unicode 标量值）、正整数 `u32` 类型 `quantity`（`1..=2_147_483_647`）以及十进制 `String` 类型 `unit_amount`（计价币种与账单币种一致）；可选字段 `description`（纯文本，不超过 2000 个标量值）为 `Option<String>`，值为 `None` 时不会序列化到请求体中。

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

- **以 `amount` 为准：** `amount` 是精确的订单总额，服务端绝不会根据 `sum(quantity * unit_amount)` 重新计算。
- **首次成功重放：** 首次成功创建会将 `order.products` 固化在账单上。使用相同的 `external_order_id` 和未变更的 `(amount, currency, network)` 发起幂等重放时，即使 `products` 有变化，服务端也会返回 HTTP 200 以及原始的 `Invoice` 和 `order.products`；若修改了 `(amount, currency, network)`，则会返回 HTTP `409`（`invoice_idempotency_conflict`）的 `Error::Api`。历史账单及 `amount-only` 账单返回的 `order.products == None`。
- **Webhook：** 签名后的账单 Webhook 不包含 `products` 字段。

### 从 `1.x` 升级到 `2.0.0`（破坏性变更）

`paymos` `2.0.0`（`SDK_VERSION = "2.0.0"`）在 `CreateInvoiceRequest` 和 `Order` 中新增了字段 `pub products: Option<Vec<InvoiceProduct>>`。由于 `CreateInvoiceRequest` 和 `Order` 拥有公开字段且未实现 `Default`，这对结构体字面量和穷举结构体模式匹配属于源码级破坏性变更：

- 在现有的 `CreateInvoiceRequest { ... }` 结构体字面量中添加 `products: None`，即可保持完全一致的 `amount-only` 请求行为。
- 构造或模式匹配 `paymos::Order` 时，请补充 `products` 字段（或使用 `..`）。
- 现有的 `1.x` 客户端对于 `amount-only` 账单仍与服务端保持协议兼容。

## 游标分页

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

分页器会在达到配置的页数上限时停止，并拒绝任何重复返回的游标。

## 目录查询、汇率与项目支付方式

```rust,no_run
# use paymos::{PaymosClient, RatesParams};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// 公开资产与网络目录 — GET /v1/catalog（不发送 API 密钥或 HMAC 请求头）
let catalog = paymos.catalog().get().await?;

// 实时汇率 — GET /v1/rates（支持 pk_ 或 rk_ 密钥）
let rates = paymos
    .rates()
    .get(&RatesParams {
        currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
        fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
    })
    .await?;

// 项目支付方式与 payment_window_seconds — GET /v1/projects/{project_id}/payment-methods（需要 pk_ 密钥）
let methods = paymos.projects().payment_methods("prj_xxxxxxxxxxxx").await?;
println!("{}s, {} methods", methods.payment_window_seconds, methods.items.len());
# let _ = (catalog, rates);
# Ok(())
# }
```

## 提现、费用预估与幂等校验

发起提现前，使用出款密钥（`rk_test_...` 或 `rk_live_...`）查询可用网络、最低限额、手续费以及目标地址的 `warm`/`cold` 预估：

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
        max_fee: Some("2.00".to_owned()), // 可选手续费上限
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

// 广播上链后，提现列表条目包含可选的 tx_hash 与 explorer_url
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

传入 `max_fee` 可在实时手续费超过上限时直接拒绝出款（`409 withdrawal_fee_exceeded`，附带 `err.actual_fee` 与 `err.max_fee`）。`withdrawals().create()` 在重放时严格校验参数：相同 `external_order_id` 且参数完全一致返回 HTTP `200` 与 `Idempotent-Replayed: true`，参数不一致则返回 `Error::Api`（`409 withdrawal_idempotency_conflict`），可通过 `err.existing_withdrawal_id` 和 `err.conflicting_fields` 查看冲突详情。

## 账单退款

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

发起退款需要使用 `Payment` 密钥。`Full` 退回全部剩余已付金额；`Overpayment` 退回全部剩余超付金额。退款金额由服务端计算，并自动选择首次入账的付款地址作为收款方。针对 100 的订单实际支付 120 时，超付模式退回 20，全额模式退回 120；超付退款完成后，再发起一次全额退款会退回 100。

创建接口仅发送 `invoice_id`、`mode` 和 `external_order_id`。遇到结果不确定的情况时，请保持相同的幂等键与模式重试：首次请求返回 201，幂等重放返回 200 并附带原退款对象，若在同一幂等键下更改模式则会返回结构化的 409 错误。退款响应提供只读访问方法，并将金额保留为十进制字符串。列表查询在当前凭证所属的项目与环境范围内支持 `invoice_id`、可重复的 `status`、RFC 3339 格式的 `created_from`/`created_to`、`cursor` 和 `limit` 过滤条件。在沙盒环境中模拟完成退款，请调用 `paymos.refunds().simulate_completion(refund.withdrawal_id())`。

## 支付通道

支付通道是为单个付款方分配的一组可长期复用的充值地址。创建通道、读取各网络地址，随后轮询已确认充值记录流并持久化返回的游标。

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

接入时容易踩坑的四个细节：

- 重复传入相同的 `external_id` 会返回**同一个**通道——状态码是 `200` 而非 `201`，两种响应体都是通道对象。在每次结账时直接调用即可；重复调用既不会创建重复通道，也不会报错。
- 某个网络通道的 `address` 在**该网络完成地址分配前**为 `None`，一旦出现便永不变更。`None` 表示“尚未就绪”，而不是“无地址”——只向付款方展示已经分配出地址的网络。
- `minimum_deposit: None` 表示“当前无法给出最小充值额报价”，而非“没有最低限额”。把 `None` 当成 0 会导致商户接受低于实时最小额度的充值，而这类充值不会被入账。
- `next_cursor` 是普通的 `String` 且**永远**不为空，即便该页没有任何数据也是如此。请保存它并在下次轮询时从该游标继续，切勿像账单分页器那样循环到它为空为止：这样的循环要么无限空转，更糟的是在遇到第一个空闲页时提前退出，导致商户对账在不知不觉中落后。`confirmed_from` 仅用于首次轮询的下界过滤——之后均以保存的游标作为续传机制。

## 401 与 403 是两类截然不同的问题

**401** 表示凭证缺失、格式有误或无法验证——请检查密钥或签名时钟，并立即停止重试。

**403** 表示凭证本身已通过校验，但被其他规则拒绝。它涵盖两种完全不同的场景：

- **当前接口用错了密钥类型** — `payout_key_required`、`payment_key_required`、`forbidden`；
- **密钥本身没问题，但账户或项目状态不允许该操作** — `whitelist_required`、`merchant_suspended`、`widget_inactive`、`terminal_not_enabled`、`not_sandbox`。

客户填入一个尚未加入白名单的提现地址就属于第二种情况：你的 API 凭证没有任何问题，此时把值班工程师叫醒去排查密钥只会南辕北辙。决定如何处理前，务必先根据错误 `code` 分支判断。

`ApiErrorKind::Permission` 是独立于 `ApiErrorKind::Authentication` 的枚举变体。该枚举带有 `#[non_exhaustive]` 属性，因此新增该变体不会破坏现有的 `match` 分支。

## 错误处理与重试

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

客户端仅对幂等 HTTP 方法重试传输层错误与 5xx 响应。对于 HTTP 429，由于 API 在处理请求之前即已拒绝限流请求，因此 POST 请求也会自动重试，并遵守 `Retry-After` 响应头。对于会修改状态的请求，遇到结果不明确的传输错误或通用服务端错误时绝不会自动重试。

## 验证 Webhook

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

请在解析 JSON 之前传入精确的原始请求字节。API 请求签名对规范化请求使用 Base64 编码的 HMAC-SHA256，而 Webhook 签名对 `{timestamp}.{raw_body}` 使用小写十六进制 HMAC-SHA256，两者刻意设计为不同格式。

### 支付通道充值事件

三个 `payment_channel.deposit.*` 事件的载荷均为完整的 `PaymentChannelDeposit`，直接将其作为类型参数传入即可：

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

充值记录流与充值 Webhook 上报的是同一批充值，因此两条路径都应统一走同一个以充值自身 `id`（`pcd_...`）作为幂等键的 `credit_deposit`。先核对 `project_id` 和 `is_test` 是否与当前配置一致，然后在同一个数据库事务中，将 `id` 插入以该字段为主键的数据表（在 PostgreSQL 中使用 `INSERT ... ON CONFLICT (deposit_id) DO NOTHING`），且仅在该插入实际新增了一行时才把 `net` 累加到付款方余额。这样一来，重复投递、其他 Webhook 端点的副本或重新读取的充值记录流页面都不会重复入账。

`event.event_id` 标识的是单次投递，而非单笔资金入账。Paymos 会为每个订阅了该事件的 Webhook 端点生成各自独立的事件及其专属 `event_id`，同一账单或充值后续触发的每个事件也都有各自的 `event_id`。你可以保存 `event_id` 来跳过重复投递的请求，但资金入账与订单履约必须以业务实体作为唯一键：账单事件对应账单/订单，充值事件对应充值自身的 `id`。

**`confirming` 与 `reorged` 均为提示性事件，且可能乱序到达。** 同一笔充值的 `confirming` 可能晚于 `confirmed` 到达，`reorged` 也可能被后续的 `confirmed` 覆盖。仅在收到 `payment_channel.deposit.confirmed` 且 `is_final` 为 `true` 时执行入账，并禁止提示性事件回退已确认的充值状态。在 `confirming` 阶段提前入账发货，意味着遇到区块重组（reorg）时资金仍可能被回滚。

## 发布完整性

每个版本均构建自 [`Paymos-labs/rust-sdk`](https://github.com/Paymos-labs/rust-sdk) 仓库中不可变的 `vMAJOR.MINOR.PATCH` 标签。Crate 版本号与 `paymos-rust/<version>` User-Agent 源自同一发布计划。完整的语言中立一致性契约随包附带于 `conformance/contract.json`，并由测试套件自动校验。

- 文档：[paymos.io/zh-hans/docs/server-sdks](https://paymos.io/zh-hans/docs/server-sdks)
- API 参考：[docs.rs/paymos](https://docs.rs/paymos)
- 安全报告：[security@paymos.io](mailto:security@paymos.io)

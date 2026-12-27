# Paymos Rust SDK

[English](README.md) | [简体中文](README.zh-CN.md) | [Русский](README.ru.md) | [Español](README.es.md) | [Deutsch](README.de.md) | **Türkçe**

[Paymos Merchant API](https://paymos.io/tr/docs) için resmî asenkron Rust istemcisi. Tipli faturalar, çekimler, iadeler, bakiyeler, onaylı yatırma akışıyla müşteriye özel statik cüzdanlar, imleç (cursor) sayfalama, yapılandırılmış hatalar, otomatik istek imzalama, güvenli yeniden denemeler ve ham istek gövdesi üzerinden webhook doğrulama sunar.

[![İzleyin: 10 Dakikada Paymos API Hızlı Başlangıç — Sandbox'tan İmzalı Webhook'lara](https://i.ytimg.com/vi/aHQfHszuRBo/maxresdefault.jpg)](https://www.youtube.com/watch?v=aHQfHszuRBo)

> **Video anlatım (1:22, 6 dilde altyazılı):** [YouTube'da izleyin](https://www.youtube.com/watch?v=aHQfHszuRBo)

## Gereksinimler

- Rust 1.86 veya daha yeni sürüm;
- Tokio çalışma zamanı;
- sunucu tarafı bir Paymos Payment veya Payout API anahtarı.

Bir API gizli anahtarını asla tarayıcı JavaScript kodunda, mobil ikili dosyada, URL'de veya günlük (log) kayıtlarında açığa çıkarmayın.

## Kurulum

```bash
cargo add paymos
```

## Fatura oluşturma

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

Tutarlar her zaman nokta ondalıklı `String` olarak iletilir ve döndürülür; ikili kayan nokta (floating point) üzerinden dönüştürmeyin.

### Ürün kalemleri (`products[]`)

Barındırılan ödeme sayfasında satın alma ayrıntılarını göstermek için `products: Some(vec![...])` (`1..=50` adet `paymos::InvoiceProduct` öğesi) veya uyumlu, yalnızca tutar içeren (`amount-only`) bir fatura için `products: None` geçin. Her `InvoiceProduct` için `title` (<= 200 Unicode skaler değeri), pozitif `u32` `quantity` (`1..=2_147_483_647`) ve ondalık `String` `unit_amount` (fatura para biriminde) zorunludur; isteğe bağlı `description` (düz metin, <= 2000 skaler) bir `Option<String>` alanıdır ve `None` olduğunda istek gövdesine dâhil edilmez.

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

- **Yetkili `amount`:** `amount`, siparişin kesin toplam tutarıdır ve asla `sum(quantity * unit_amount)` üzerinden yeniden hesaplanmaz.
- **İlk başarı tekrarı:** İlk başarılı oluşturma çağrısı, fatura üzerindeki `order.products` alanını sabitler. Aynı `external_order_id` değerini değişmemiş `(amount, currency, network)` ile yeniden göndermek, `products` değişmiş olsa bile orijinal `Invoice` ve `order.products` ile HTTP 200 döndürür; `(amount, currency, network)` alanlarını değiştirmek ise HTTP `409` (`invoice_idempotency_conflict`) içeren `Error::Api` döndürür. Eski ve `amount-only` faturalar `order.products == None` döndürür.
- **Webhook'lar:** İmzalı fatura webhook'ları `products` alanını içermez.

### `1.x` sürümünden `2.0.0` sürümüne yükseltme (geriye dönük uyumsuz değişiklik)

`paymos` `2.0.0` (`SDK_VERSION = "2.0.0"`), `CreateInvoiceRequest` ve `Order` yapılarına `pub products: Option<Vec<InvoiceProduct>>` alanını ekler. `CreateInvoiceRequest` ve `Order` genel (public) alanlara sahip olduğu ve `Default` implementasyonu içermediği için bu, struct literalleri ve kapsamlı struct desen eşleştirmeleri açısından kaynak kodu düzeyinde uyumsuz bir değişikliktir:

- Uyumlu `amount-only` istek davranışını birebir korumak için mevcut `CreateInvoiceRequest { ... }` struct literallerine `products: None` ekleyin.
- `paymos::Order` oluştururken veya desen eşleştirirken `products` alanını (veya `..`) ekleyin.
- Mevcut `1.x` istemcileri `amount-only` faturalar için sunucuyla protokol düzeyinde uyumluluğunu korur.

## İmleç (cursor) sayfalama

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

Sayfalayıcı yapılandırılan sayfa sınırında durur ve birden fazla kez dönen herhangi bir imleci reddeder.

## Katalog, kurlar ve ödeme yöntemleri

```rust,no_run
# use paymos::{PaymosClient, RatesParams};
# async fn example(paymos: PaymosClient) -> Result<(), paymos::Error> {
// Herkese açık varlık ve ağ kataloğu — GET /v1/catalog (API anahtarı veya HMAC başlığı olmadan)
let catalog = paymos.catalog().get().await?;

// Güncel kurlar — GET /v1/rates (Payment pk_ veya Payout rk_ anahtarı)
let rates = paymos
    .rates()
    .get(&RatesParams {
        currency: Some(vec!["USDT".to_owned(), "USDC".to_owned()]),
        fiat: Some(vec!["USD".to_owned(), "EUR".to_owned()]),
    })
    .await?;

// Proje ödeme yöntemleri ve payment_window_seconds — GET /v1/projects/{project_id}/payment-methods (pk_ anahtarı)
let methods = paymos.projects().payment_methods("prj_xxxxxxxxxxxx").await?;
println!("{}s, {} methods", methods.payment_window_seconds, methods.items.len());
# let _ = (catalog, rates);
# Ok(())
# }
```

## Çekimler, komisyon tahmini ve idempotans

Çekim oluşturmadan önce bir Payout anahtarıyla (`rk_test_...` veya `rk_live_...`) uygun ağları, alt limitleri, komisyonları ve `warm`/`cold` hedef tahminini kontrol edin:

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
        max_fee: Some("2.00".to_owned()), // isteğe bağlı komisyon tavanı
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

// Çekim ağa yayınlandıktan sonra liste öğelerinde tx_hash ve explorer_url yer alır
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

`max_fee` tanımlandığında canlı ağ komisyonu tavanı aşarsa işlem `409 withdrawal_fee_exceeded` (`err.actual_fee`, `err.max_fee`) ile reddedilir. `withdrawals().create()` tekrarda parametreleri sıkı biçimde doğrular: aynı `external_order_id` ve birebir aynı parametrelerle tekrar çağrı HTTP `200` ile `Idempotent-Replayed: true` döndürür; farklı parametrelerde `Error::Api` (`409 withdrawal_idempotency_conflict`, `err.existing_withdrawal_id` ve `err.conflicting_fields`) döner.

## Fatura iadeleri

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

İadeler bir Payment anahtarı gerektirir. `Full` kalan ödemeyi, `Overpayment` ise kalan fazla ödemeyi iade eder. Sunucu tutarı hesaplar ve alıcı olarak ilk yatırmayı gönderen adresi seçer. 100 tutarındaki bir siparişe yapılan 120'lik ödeme, `Overpayment` modunda 20, `Full` modunda 120 döndürür. Fazla ödeme iadesi tamamlandıktan sonra yeni bir tam iade 100 döndürür.

`create` yalnızca `invoice_id`, `mode` ve `external_order_id` alanlarını gönderir. Sonucu belirsiz bir çağrıdan sonra aynı anahtarı ve modu koruyun: yeni istek 201, tekrar istek mevcut iadeyle 200 döndürür; aynı anahtar altında modu değiştirmek yapılandırılmış bir 409 hatası döndürür. İade yanıtları salt okunur erişim metotları sunar ve tutarları ondalık dize olarak korur. `list`, kimlik bilgisinin proje ve ortam kapsamında `invoice_id`, tekrarlanabilir `status`, RFC 3339 `created_from`/`created_to`, `cursor` ve `limit` filtrelerini destekler. Sandbox ortamında tamamlamayı simüle etmek için `paymos.refunds().simulate_completion(refund.withdrawal_id())` çağrısını yapın.

## Ödeme kanalları

Bir kanal, tek bir ödeyiciye ait yeniden kullanılabilir yatırma adresleri kümesidir. Kanalı oluşturun, ağlarını okuyun, ardından onaylı yatırma akışını düzenli olarak sorgulayıp döndürdüğü imleci kaydedin.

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

Varsayımla hareket eden entegratörlerin takıldığı dört nokta:

- Aynı `external_id` ile tekrar çağrı yapmak **aynı** kanalı döndürür — `201` yerine `200` döner ve her iki yanıt gövdesi de kanaldır. Her ödeme adımında güvenle çağırın; tekrar çağrı ne kopya oluşturur ne de hata verir.
- Bir ağın `address` alanı, **o ağın provizyonu tamamlanana kadar** `None` kalır ve göründükten sonra asla değişmez. `None`, "adres yok" değil "henüz hazır değil" anlamına gelir — ödeyiciye yalnızca adresi atanmış ağları sunun.
- `minimum_deposit: None`, "alt limit yok" değil "şu anda minimum tutar belirlenemiyor" anlamına gelir. `None` değerini sıfır gibi ele almak, üye iş yerinin canlı minimum tutarın altında kalan ve asla hesaba geçmeyecek bir yatırmayı kabul etmesine yol açar.
- `next_cursor` düz bir `String` değeridir ve öğe içermeyen bir sayfada bile **asla** boş değildir. Bunu saklayın ve sonraki sorguda buradan devam edin. Fatura sayfalayıcısının bittiği gibi boş olana kadar döngü kurmayın: böyle bir döngü ya sonsuza dek döner ya da daha kötüsü ilk boş sayfada durarak üye iş yerinin mutabakatını sessizce geride bırakır. `confirmed_from` yalnızca ilk sorgunun alt sınırıdır — sonrasında devam etme mekanizması saklanan imleçtir.

## 401 ve 403 farklı sorunlardır

**401**, kimlik bilgisinin eksik, bozuk veya doğrulanamaz olduğu anlamına gelir — anahtarı ya da imzalama saatini düzeltin ve yeniden denemeyi durdurun.

**403**, kimlik bilgisinin kabul edildiği ancak başka bir kuralın isteği reddettiği anlamına gelir. Çok farklı iki durumu kapsar:

- **bu çağrı için yanlış anahtar türü kullanılmıştır** — `payout_key_required`, `payment_key_required`, `forbidden`;
- **anahtar doğrudur ancak hesap veya proje durumu izin vermemektedir** — `whitelist_required`, `merchant_suspended`, `widget_inactive`, `terminal_not_enabled`, `not_sandbox`.

Bir müşterinin henüz beyaz listede (whitelist) olmayan bir çekim adresi girmesi ikinci duruma girer: kimlik bilgilerinizde hiçbir sorun yoktur ve bunun için nöbetçi mühendisi uyandırmak yanlış bir adımdır. Ne yapacağınıza karar vermeden önce her zaman hata `code` değerine göre dallanın.

`ApiErrorKind::Permission`, `ApiErrorKind::Authentication` varyantından ayrı bir varyanttır. Enum `#[non_exhaustive]` olduğundan bunun eklenmesi mevcut `match` ifadelerini bozmaz.

## Hatalar ve yeniden denemeler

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

İstemci, aktarım hatalarını ve 5xx yanıtlarını yalnızca idempotent metotlar için yeniden dener. HTTP 429, API isteği işlemeden önce reddettiği için bir POST isteğini de yeniden deneyebilir. `Retry-After` başlığı dikkate alınır. Durum değiştiren bir istek, belirsiz bir aktarım hatası veya genel bir sunucu hatasından sonra asla yeniden denenmez.

## Webhook doğrulama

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

JSON ayrıştırmadan önce tam olarak ham istek baytlarını iletin. API istek imzaları kanonik istek üzerinde base64 HMAC-SHA256 kullanır; webhook imzaları ise `{timestamp}.{raw_body}` üzerinde küçük harfli onaltılık (hex) HMAC-SHA256 kullanır. Bu fark kasıtlıdır.

### Ödeme kanalı yatırma olayları

Üç `payment_channel.deposit.*` olayının her biri yük (payload) olarak tam bir `PaymentChannelDeposit` taşır; bunu tür parametresi olarak geçmeniz yeterlidir:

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

Yatırma akışı ve yatırma webhook'u aynı yatırma işlemlerini bildirir; bu nedenle her ikisi de yatırma işleminin kendi `id` (`pcd_...`) değeriyle anahtarlanan tek bir `credit_deposit` fonksiyonundan geçer. `project_id` ve `is_test` alanlarını kendi yapılandırmanızla karşılaştırın; ardından tek bir veritabanı işlemi (transaction) içinde `id` değerini birincil anahtar olduğu tabloya ekleyin (PostgreSQL'de `INSERT ... ON CONFLICT (deposit_id) DO NOTHING`) ve yalnızca bu ekleme yeni bir satır oluşturduğunda `net` tutarını ödeyicinin bakiyesine ekleyin. Böylece ikinci bir teslimat, ikinci bir uç noktanın kopyası veya yeniden okunan bir akış sayfası hiçbir şey eklemez.

`event.event_id` tek bir ödemeyi değil, tek bir teslimatı tanımlar. Paymos, olaya abone olan her webhook uç noktası için kendi `event_id` değerine sahip ayrı bir olay oluşturur ve aynı fatura ya da yatırmaya ilişkin sonraki her olayın da kendi `event_id` değeri olur. Yeniden gönderilen bir isteği atlamak için `event_id` değerini saklayın, ancak bakiye kaydını ve sipariş teslimini iş kimliğine bağlayın: fatura olayları için fatura/sipariş, yatırma olayları için yatırma `id` değeri.

**`confirming` ve `reorged` bilgilendirme amaçlıdır ve sırasız ulaşabilir.** Aynı yatırma için `confirming`, `confirmed` olayından sonra gelebilir ve bir `reorged` olayı daha sonraki bir `confirmed` ile geçersiz kılınabilir. Yalnızca `is_final` değeri `true` olan `payment_channel.deposit.confirmed` olayında bakiye ekleyin ve bilgilendirme amaçlı bir olayın zaten onaylandığını bildiğiniz bir yatırmayı geri almasına asla izin vermeyin. `confirming` aşamasında bakiye eklemek, bir zincir yeniden düzenlemesinin (reorg) hâlâ geri alabileceği fonlar karşılığında ürün teslim etmek anlamına gelir.

## Sürüm bütünlüğü

Her sürüm [`Paymos-labs/rust-sdk`](https://github.com/Paymos-labs/rust-sdk) deposundaki değiştirilemez bir `vMAJOR.MINOR.PATCH` etiketinden derlenir. Crate sürümü ve `paymos-rust/<version>` User-Agent değeri aynı sürüm planından basılır. Dilden bağımsız tam uyumluluk sözleşmesi `conformance/contract.json` içinde dağıtılır ve test paketi tarafından çalıştırılır.

- Dokümantasyon: [paymos.io/tr/docs/server-sdks](https://paymos.io/tr/docs/server-sdks)
- API referansı: [docs.rs/paymos](https://docs.rs/paymos)
- Güvenlik bildirimleri: [security@paymos.io](mailto:security@paymos.io)

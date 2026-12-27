//! Official async Rust SDK for the Paymos Merchant API.
//!
//! Amounts are always dot-decimal strings. API secrets belong only on trusted
//! servers. The client signs every request and provides a separate raw-body
//! verifier for webhook signatures.

mod client;
mod error;
mod models;
pub mod signing;
mod version;
mod webhook;

pub use client::{
    Balances, CatalogResource, ClientBuilder, InvoicePager, Invoices, PaymentChannelDeposits,
    PaymentChannelPager, PaymentChannels, PaymosClient, Projects, RatesResource, Refunds, System,
    WithdrawalPager, Withdrawals,
};
pub use error::{ApiError, ApiErrorKind, Error, ProblemError};
pub use models::{
    Balance, Catalog, CatalogItem, CreateInvoiceRequest, CreatePaymentChannelRequest,
    CreateWithdrawalRequest, CursorPage, EstimateWithdrawalRequest, Invoice, InvoiceListItem,
    InvoiceListParams, InvoiceProduct, InvoiceSimulationStage, InvoiceStatus, Order, Payment,
    PaymentChannel, PaymentChannelDeposit, PaymentChannelDepositFeedBlockage,
    PaymentChannelDepositFeedPage, PaymentChannelDepositFeedParams, PaymentChannelListParams,
    PaymentChannelNetwork, PaymentChannelToken, ProjectPaymentMethodItem, ProjectPaymentMethods,
    RateItem, Rates, RatesParams, Refund, RefundListParams, RefundMode, ServerTime,
    SimulateDepositRequest, SimulateDepositStage, Transfer, Withdrawal, WithdrawalEstimate,
    WithdrawalLimits, WithdrawalListParams, WithdrawalOptionItem, WithdrawalOptions,
    WithdrawalStatus,
};
pub use version::SDK_VERSION;
pub use webhook::{WebhookError, WebhookEvent, WebhookVerifier};

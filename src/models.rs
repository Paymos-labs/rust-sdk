use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! extensible_status {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        #[doc = concat!("A forward-compatible `", stringify!($name), "` value.")]
        #[derive(Clone, Debug, Eq, Hash, PartialEq)]
        #[non_exhaustive]
        pub enum $name {
            $(#[doc = concat!("Wire value `", $wire, "`.")] $variant,)+
            /// A newer server value not known by this SDK version.
            Unknown(String),
        }

        impl $name {
            /// Returns the exact snake-case wire value.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    Self::Unknown(value) => value,
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where S: Serializer {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where D: Deserializer<'de> {
                let value = String::deserialize(deserializer)?;
                Ok(match value.as_str() {
                    $($wire => Self::$variant,)+
                    _ => Self::Unknown(value),
                })
            }
        }
    };
}

extensible_status!(InvoiceStatus {
    AwaitingClient => "awaiting_client",
    AwaitingPayment => "awaiting_payment",
    Confirming => "confirming",
    UnderpaidWaiting => "underpaid_waiting",
    Paid => "paid",
    PaidOver => "paid_over",
    Underpaid => "underpaid",
    Expired => "expired",
    Cancelled => "cancelled",
});

extensible_status!(WithdrawalStatus {
    Created => "created",
    PendingReview => "pending_review",
    Signed => "signed",
    Cancelling => "cancelling",
    Completed => "completed",
    Failed => "failed",
    Cancelled => "cancelled",
});

/// Line item displayed on the checkout summary for an invoice.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InvoiceProduct {
    /// Non-empty item title (up to 200 Unicode scalar values).
    pub title: String,
    /// Optional plain-text item description (omitted on wire when `None`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Positive item quantity (`1..=2_147_483_647`).
    pub quantity: u32,
    /// Dot-decimal unit price in the order currency.
    pub unit_amount: String,
}

/// Input for creating an invoice. Monetary amounts stay decimal strings.
#[derive(Clone, Debug, Serialize)]
pub struct CreateInvoiceRequest {
    /// Project that owns the invoice.
    pub project_id: String,
    /// Dot-decimal order amount.
    pub amount: String,
    /// Order currency, such as `USD`.
    pub currency: String,
    /// Merchant idempotency identifier.
    pub external_order_id: String,
    /// Optional preselected network code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// Optional whole-number customer-paid fee percentage, from 0 through 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_fee_percent: Option<u8>,
    /// Optional merchant customer identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    /// Optional product line items (`1..=50`) shown on the checkout summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub products: Option<Vec<InvoiceProduct>>,
}

/// Filters accepted by the invoice list endpoint.
#[derive(Clone, Debug, Default)]
pub struct InvoiceListParams {
    /// Maximum items returned by one page.
    pub limit: Option<u32>,
    /// Opaque cursor returned by the preceding page.
    pub cursor: Option<String>,
    /// Status filters. Repeated query values are emitted in sorted order.
    pub status: Option<Vec<InvoiceStatus>>,
    /// Merchant order identifier filter.
    pub external_order_id: Option<String>,
    /// Project filter.
    pub project_id: Option<String>,
    /// Inclusive Unix-seconds lower creation bound.
    pub created_from: Option<i64>,
    /// Inclusive Unix-seconds upper creation bound.
    pub created_to: Option<i64>,
}

impl InvoiceListParams {
    pub(crate) fn query_pairs(&self) -> Result<Vec<(String, String)>, crate::Error> {
        let mut values = Vec::new();
        push_option(&mut values, "limit", self.limit);
        push_string(&mut values, "cursor", self.cursor.as_deref());
        if let Some(statuses) = &self.status {
            if statuses.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "invoice status filter cannot be empty".to_owned(),
                ));
            }
            values.extend(
                statuses
                    .iter()
                    .map(|status| ("status".to_owned(), status.as_str().to_owned())),
            );
        }
        push_string(
            &mut values,
            "external_order_id",
            self.external_order_id.as_deref(),
        );
        push_string(&mut values, "project_id", self.project_id.as_deref());
        push_option(&mut values, "created_from", self.created_from);
        push_option(&mut values, "created_to", self.created_to);
        Ok(values)
    }
}

/// Merchant order embedded in an invoice.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Order {
    /// Merchant order identifier.
    pub external_id: String,
    /// Optional merchant customer identifier.
    pub client_id: Option<String>,
    /// Dot-decimal order amount.
    pub amount: String,
    /// Order currency.
    pub currency: String,
    /// Selected network, when known.
    pub network: Option<String>,
    /// Product line items frozen on the invoice at creation, when supplied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub products: Option<Vec<InvoiceProduct>>,
}

/// Blockchain transfer contributing to an invoice.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Transfer {
    /// Transaction hash.
    pub tx_hash: String,
    /// Dot-decimal transfer amount.
    pub amount: String,
    /// Transfer confirmation status.
    pub status: String,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Confirmation timestamp in Unix seconds.
    pub confirmed_at: Option<i64>,
    /// Confirmations required for settlement.
    pub required_confirmations: Option<u32>,
    /// Estimated confirmation timestamp in Unix seconds.
    pub estimated_confirmation_at: Option<i64>,
    /// Public explorer URL.
    pub explorer_url: Option<String>,
}

/// Payment details selected for an invoice.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Payment {
    /// Token currency.
    pub currency: String,
    /// Network code.
    pub network: String,
    /// Numeric chain identifier.
    pub chain_id: i64,
    /// Token contract address, when applicable.
    pub contract_address: Option<String>,
    /// Expected dot-decimal token amount.
    pub expected: String,
    /// Deposit address, when allocated.
    pub address: Option<String>,
    /// Applied exchange rate.
    pub exchange_rate: Option<String>,
    /// Amount observed on chain.
    pub paid: Option<String>,
    /// Amount still due.
    pub remaining: Option<String>,
    /// Merchant fee.
    pub fee: Option<String>,
    /// Merchant net amount.
    pub net: Option<String>,
    /// Observed transfers.
    pub transfers: Option<Vec<Transfer>>,
}

/// Full invoice contract returned by the Merchant API.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Invoice {
    /// Paymos invoice identifier.
    pub invoice_id: String,
    /// Owning project identifier.
    pub project_id: String,
    /// Current invoice status.
    pub status: InvoiceStatus,
    /// Whether the status can no longer change.
    pub is_final: bool,
    /// Whether this is a sandbox invoice.
    pub is_test: bool,
    /// Hosted payment URL.
    pub payment_url: String,
    /// Merchant order data.
    pub order: Order,
    /// Payment selection and settlement details.
    pub payment: Option<Payment>,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Last update timestamp in Unix seconds.
    pub updated_at: i64,
    /// Expiration timestamp in Unix seconds.
    pub expires_at: Option<i64>,
    /// Completion timestamp in Unix seconds.
    pub completed_at: Option<i64>,
    /// invoice-late-payment: the late-payment fact — money crossed the invoice's total after it
    /// had already closed as expired/underpaid. Unix seconds; None while the invoice has no late
    /// mark — the server omits the field then. `status` keeps its terminal
    /// meaning — this marker travels beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_late_at: Option<i64>,
}

/// Compact invoice returned from the list endpoint.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct InvoiceListItem {
    /// Paymos invoice identifier.
    pub invoice_id: String,
    /// Owning project identifier.
    pub project_id: String,
    /// Merchant order identifier.
    pub external_order_id: String,
    /// Optional merchant customer identifier.
    pub client_id: Option<String>,
    /// Current status.
    pub status: InvoiceStatus,
    /// Whether the status is terminal.
    pub is_final: bool,
    /// Whether this is a sandbox invoice.
    pub is_test: bool,
    /// Dot-decimal order amount.
    pub amount: String,
    /// Order currency.
    pub currency: String,
    /// Selected network, when known.
    pub network: Option<String>,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Expiration timestamp in Unix seconds.
    pub expires_at: Option<i64>,
    /// Completion timestamp in Unix seconds.
    pub completed_at: Option<i64>,
    /// invoice-late-payment: additive late mark, Unix seconds; None while there is no mark (field omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_late_at: Option<i64>,
}

/// Input for creating a withdrawal. Monetary amounts stay decimal strings.
#[derive(Clone, Debug, Serialize)]
pub struct CreateWithdrawalRequest {
    /// Destination blockchain address.
    pub destination_address: String,
    /// Network code.
    pub network: String,
    /// Token currency.
    pub currency: String,
    /// Dot-decimal withdrawal amount.
    pub amount: String,
    /// Merchant idempotency identifier.
    pub external_order_id: String,
    /// Optional maximum acceptable withdrawal fee as a decimal string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee: Option<String>,
}

/// Filters accepted by the withdrawal list endpoint.
#[derive(Clone, Debug, Default)]
pub struct WithdrawalListParams {
    /// Maximum items returned by one page.
    pub limit: Option<u32>,
    /// Opaque cursor returned by the preceding page.
    pub cursor: Option<String>,
    /// Status filters.
    pub status: Option<Vec<WithdrawalStatus>>,
    /// Merchant order identifier filter.
    pub external_order_id: Option<String>,
    /// Inclusive Unix-seconds lower creation bound.
    pub created_from: Option<i64>,
    /// Inclusive Unix-seconds upper creation bound.
    pub created_to: Option<i64>,
}

impl WithdrawalListParams {
    pub(crate) fn query_pairs(&self) -> Result<Vec<(String, String)>, crate::Error> {
        let mut values = Vec::new();
        push_option(&mut values, "limit", self.limit);
        push_string(&mut values, "cursor", self.cursor.as_deref());
        if let Some(statuses) = &self.status {
            if statuses.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "withdrawal status filter cannot be empty".to_owned(),
                ));
            }
            values.extend(
                statuses
                    .iter()
                    .map(|status| ("status".to_owned(), status.as_str().to_owned())),
            );
        }
        push_string(
            &mut values,
            "external_order_id",
            self.external_order_id.as_deref(),
        );
        push_option(&mut values, "created_from", self.created_from);
        push_option(&mut values, "created_to", self.created_to);
        Ok(values)
    }
}

/// Full withdrawal contract returned by the Merchant API.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Withdrawal {
    /// Paymos withdrawal identifier.
    pub withdrawal_id: String,
    /// Merchant order identifier.
    pub external_order_id: String,
    /// Current withdrawal status.
    pub status: WithdrawalStatus,
    /// Whether the status is terminal.
    pub is_final: bool,
    /// Whether this is a sandbox withdrawal.
    pub is_test: bool,
    /// Dot-decimal requested amount.
    pub amount: String,
    /// Dot-decimal fee.
    pub fee: Option<String>,
    /// Token currency.
    pub currency: String,
    /// Network code.
    pub network: String,
    /// Destination blockchain address.
    pub destination_address: String,
    /// Broadcast transaction hash, when available on get or list responses.
    #[serde(default)]
    pub tx_hash: Option<String>,
    /// Public explorer URL, when available on get or list responses.
    #[serde(default)]
    pub explorer_url: Option<String>,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Completion timestamp in Unix seconds.
    pub completed_at: Option<i64>,
    /// Failure timestamp in Unix seconds.
    pub failed_at: Option<i64>,
    /// Cancellation timestamp in Unix seconds.
    pub cancelled_at: Option<i64>,
}

/// Server-calculated invoice refund mode.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefundMode {
    /// Return the entire remaining payment.
    Full,
    /// Return the entire remaining overpayment.
    Overpayment,
}

/// Filters accepted by the refund list endpoint.
#[derive(Clone, Debug, Default)]
pub struct RefundListParams {
    /// Maximum items returned by one page.
    pub limit: Option<u32>,
    /// Opaque cursor returned by the preceding page.
    pub cursor: Option<String>,
    /// Owning invoice filter.
    pub invoice_id: Option<String>,
    /// Status filters.
    pub status: Option<Vec<WithdrawalStatus>>,
    /// Inclusive RFC 3339 lower creation bound.
    pub created_from: Option<String>,
    /// Exclusive RFC 3339 upper creation bound.
    pub created_to: Option<String>,
}

impl RefundListParams {
    pub(crate) fn query_pairs(&self) -> Result<Vec<(String, String)>, crate::Error> {
        let mut values = Vec::new();
        push_option(&mut values, "limit", self.limit);
        push_string(&mut values, "cursor", self.cursor.as_deref());
        push_string(&mut values, "invoice_id", self.invoice_id.as_deref());
        if let Some(statuses) = &self.status {
            if statuses.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "refund status filter cannot be empty".to_owned(),
                ));
            }
            values.extend(
                statuses
                    .iter()
                    .map(|status| ("status".to_owned(), status.as_str().to_owned())),
            );
        }
        push_string(&mut values, "created_from", self.created_from.as_deref());
        push_string(&mut values, "created_to", self.created_to.as_deref());
        Ok(values)
    }
}

/// Read-only refund returned by the Merchant API. Monetary values remain strings.
///
/// ```compile_fail
/// # fn example(mut refund: paymos::Refund) {
/// refund.amount = "1".to_owned();
/// # }
/// ```
#[derive(Clone, Debug, Deserialize)]
pub struct Refund {
    #[serde(default, rename = "type")]
    wire_type: Option<String>,
    #[serde(default)]
    project_id: Option<String>,
    withdrawal_id: String,
    invoice_id: String,
    mode: RefundMode,
    external_order_id: Option<String>,
    status: WithdrawalStatus,
    #[serde(default)]
    is_final: bool,
    #[serde(default)]
    is_test: bool,
    amount: String,
    fee: Option<String>,
    currency: String,
    network: String,
    first_sender: String,
    destination_address: Option<String>,
    tx_hash: Option<String>,
    explorer_url: Option<String>,
    created_at: i64,
    completed_at: Option<i64>,
    failed_at: Option<i64>,
    cancelled_at: Option<i64>,
}

impl Refund {
    /// Wire discriminator identifying a refund rather than an ordinary payout.
    #[must_use]
    pub fn refund_type(&self) -> Option<&str> {
        self.wire_type.as_deref()
    }

    /// Owning project read from the persisted invoice.
    #[must_use]
    pub fn project_id(&self) -> Option<&str> {
        self.project_id.as_deref()
    }

    /// Withdrawal identifier used for refund reads and simulation.
    #[must_use]
    pub fn withdrawal_id(&self) -> &str {
        &self.withdrawal_id
    }

    /// Invoice that owns the refund.
    #[must_use]
    pub fn invoice_id(&self) -> &str {
        &self.invoice_id
    }

    /// Accepted refund mode.
    #[must_use]
    pub const fn mode(&self) -> RefundMode {
        self.mode
    }

    /// Merchant idempotency identifier, when supplied by the server.
    #[must_use]
    pub fn external_order_id(&self) -> Option<&str> {
        self.external_order_id.as_deref()
    }

    /// Current withdrawal status.
    #[must_use]
    pub const fn status(&self) -> &WithdrawalStatus {
        &self.status
    }

    /// Whether the server reports a terminal status.
    #[must_use]
    pub const fn is_final(&self) -> bool {
        self.is_final
    }

    /// Whether the server reports a sandbox refund.
    #[must_use]
    pub const fn is_test(&self) -> bool {
        self.is_test
    }

    /// Server-calculated dot-decimal amount.
    #[must_use]
    pub fn amount(&self) -> &str {
        &self.amount
    }

    /// Server-calculated dot-decimal fee, when available.
    #[must_use]
    pub fn fee(&self) -> Option<&str> {
        self.fee.as_deref()
    }

    /// Token currency.
    #[must_use]
    pub fn currency(&self) -> &str {
        &self.currency
    }

    /// Network code.
    #[must_use]
    pub fn network(&self) -> &str {
        &self.network
    }

    /// First deposit sender selected by the server as recipient.
    #[must_use]
    pub fn first_sender(&self) -> &str {
        &self.first_sender
    }

    /// Recipient address, when supplied by the server.
    #[must_use]
    pub fn destination_address(&self) -> Option<&str> {
        self.destination_address.as_deref()
    }

    /// Confirmed transaction hash, when available.
    #[must_use]
    pub fn tx_hash(&self) -> Option<&str> {
        self.tx_hash.as_deref()
    }

    /// Public explorer URL, when available.
    #[must_use]
    pub fn explorer_url(&self) -> Option<&str> {
        self.explorer_url.as_deref()
    }

    /// Creation timestamp in Unix seconds.
    #[must_use]
    pub const fn created_at(&self) -> i64 {
        self.created_at
    }

    /// Completion timestamp in Unix seconds.
    #[must_use]
    pub const fn completed_at(&self) -> Option<i64> {
        self.completed_at
    }

    /// Failure timestamp in Unix seconds.
    #[must_use]
    pub const fn failed_at(&self) -> Option<i64> {
        self.failed_at
    }

    /// Cancellation timestamp in Unix seconds.
    #[must_use]
    pub const fn cancelled_at(&self) -> Option<i64> {
        self.cancelled_at
    }
}

/// Input for creating a payment channel.
///
/// The pair `project_id` + `external_id` IS the idempotency key: repeating it
/// returns the channel that already exists with `200` instead of creating a
/// second one, so this is safe to call on every checkout.
#[derive(Clone, Debug, Serialize)]
pub struct CreatePaymentChannelRequest {
    /// Project that owns the channel.
    pub project_id: String,
    /// Your own stable identifier for the payer, at most 128 characters.
    pub external_id: String,
}

/// Payment-channel sandbox deposit simulation stage.
///
/// Omit it entirely to settle the deposit; sending an unknown value is rejected.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SimulateDepositStage {
    /// Publish the deposit as seen on chain but not yet settled.
    Confirming,
    /// Drive the simulated deposit through a chain reorganisation.
    Reorged,
    /// Settle the deposit. This is the default when the stage is omitted.
    Confirmed,
}

/// Input for the sandbox deposit simulation. Amounts stay decimal strings.
#[derive(Clone, Debug, Serialize)]
pub struct SimulateDepositRequest {
    /// Dot-decimal deposit amount.
    pub amount: String,
    /// Token currency, such as `USDT`.
    pub currency: String,
    /// Required rail code the simulated deposit lands on, such as `TRC20`.
    pub network: String,
    /// Lifecycle stage to drive the deposit to. Omitted defaults to confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<SimulateDepositStage>,
}

/// One token accepted on a payment-channel rail.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannelToken {
    /// Token symbol, such as `USDT`.
    pub symbol: String,
    /// Dot-decimal minimum deposit. Absent means "cannot quote a minimum right
    /// now", never "no minimum".
    pub minimum_deposit: Option<String>,
}

/// One rail of a payment channel.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannelNetwork {
    /// Rail code, such as `TRC20`.
    pub network: String,
    /// Rail status: `provisioning` or `active`.
    pub status: String,
    /// Deposit address. Absent until this rail provisions, and never changes
    /// once it appears.
    pub address: Option<String>,
    /// Tokens accepted on this rail.
    pub tokens: Vec<PaymentChannelToken>,
}

/// A payment channel: one payer's reusable set of deposit addresses.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannel {
    /// Paymos channel identifier, prefixed `pc_`.
    pub id: String,
    /// Owning project identifier.
    pub project_id: String,
    /// Merchant identifier for the payer.
    pub external_id: String,
    /// Channel status: `active`, `blocked` or `provisioning`.
    pub status: String,
    /// Whether deposits are currently credited.
    pub is_accepting_payments: bool,
    /// Whether every configured rail has an address.
    pub is_fully_provisioned: bool,
    /// Whether this is a sandbox channel.
    pub is_test: bool,
    /// Merchant fee percentage applied to deposits.
    pub applied_fee_percent: f64,
    /// Customer-paid fee percentage.
    pub customer_fee_percent: f64,
    /// Rails provisioned for this channel.
    pub networks: Vec<PaymentChannelNetwork>,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Last update timestamp in Unix seconds.
    pub updated_at: i64,
}

/// One deposit credited to a payment channel.
///
/// This is both the API resource and the `data` payload of every
/// `payment_channel.deposit.*` webhook event (`confirming`, `reorged`,
/// `confirmed`), so a handler decodes one with
/// `verifier.construct_event::<PaymentChannelDeposit>(header, raw_body)`.
///
/// ORDERING — `confirming` and `reorged` are ADVISORY and may arrive out of
/// order: a `confirming` can land after the `confirmed` for the same deposit,
/// and a `reorged` can be superseded by a later `confirmed`. Credit the
/// merchant only on `payment_channel.deposit.confirmed` with `is_final` true,
/// and never let an advisory event regress a deposit already known to be
/// confirmed. Crediting on `confirming` releases goods against money a reorg
/// can still take back.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannelDeposit {
    /// Paymos deposit identifier, prefixed `pcd_`.
    pub id: String,
    /// Channel that received the deposit.
    pub payment_channel_id: String,
    /// Owning project identifier.
    pub project_id: String,
    /// Merchant identifier of the payer that owns the channel.
    pub payment_channel_external_id: String,
    /// Deposit status: `confirming`, `reorged` or `confirmed`.
    pub status: String,
    /// Whether the status can no longer change.
    pub is_final: bool,
    /// Whether this is a sandbox deposit.
    pub is_test: bool,
    /// Token currency.
    pub currency: String,
    /// Rail code the deposit landed on.
    pub network: String,
    /// Numeric chain identifier.
    pub chain_id: i64,
    /// Token contract address, when applicable.
    pub contract_address: Option<String>,
    /// Dot-decimal amount received.
    pub gross: String,
    /// Dot-decimal Paymos fee.
    pub fee: String,
    /// Dot-decimal merchant net amount.
    pub net: String,
    /// Merchant fee percentage applied to this deposit.
    pub applied_fee_percent: f64,
    /// Customer-paid fee percentage.
    pub customer_fee_percent: f64,
    /// Transaction hash.
    pub tx_hash: String,
    /// Identifier of the underlying transfer.
    pub transfer_id: String,
    /// Sending address, when the chain exposes one.
    pub source_address: Option<String>,
    /// Channel address that received the deposit.
    pub destination_address: String,
    /// Block that included the transfer.
    pub block_height: i64,
    /// Timestamp in Unix seconds of the first including block.
    pub first_included_block_timestamp: Option<i64>,
    /// Public explorer URL.
    pub explorer_url: Option<String>,
    /// Creation timestamp in Unix seconds.
    pub created_at: i64,
    /// Last update timestamp in Unix seconds.
    pub updated_at: i64,
    /// Settlement timestamp in Unix seconds.
    pub confirmed_at: Option<i64>,
}

/// The one feed position that could not be rendered, and why.
///
/// Without it a stuck feed is byte-identical to a quiet day, and a merchant
/// cannot tell "no new payments" from "I am not seeing my money". Surface it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannelDepositFeedBlockage {
    /// The `pcd_` deposit that could not be rendered.
    pub deposit_id: String,
    /// Stable reason code: `booked_auth_missing`, `inconsistent`,
    /// `deposit_missing`, `channel_missing`, `transfer_missing` or
    /// `not_confirmed`. Contact support with the deposit identifier.
    pub reason: String,
}

/// One page of the confirmed-deposit feed.
///
/// This is deliberately NOT a [`CursorPage`]: `next_cursor` is not optional.
/// Feed positions are global across all merchants, so a page filtered down to
/// nothing still hands back a cursor past everything it skipped. The feed has
/// no last page — money keeps arriving — so never stop polling because the
/// cursor looks final. Store it and resume from it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PaymentChannelDepositFeedPage {
    /// Deposits in this page, oldest first.
    pub items: Vec<PaymentChannelDeposit>,
    /// Cursor to resume from. Always present, including on an empty page.
    pub next_cursor: String,
    /// Present only when one position could not be rendered.
    pub blocked: Option<PaymentChannelDepositFeedBlockage>,
}

/// Filters accepted by the payment-channel list endpoint.
///
/// The endpoint rejects unknown query fields outright, so this set is closed.
#[derive(Clone, Debug, Default)]
pub struct PaymentChannelListParams {
    /// Maximum items returned by one page.
    pub limit: Option<u32>,
    /// Opaque cursor returned by the preceding page.
    pub cursor: Option<String>,
    /// Status filters: `active`, `blocked` or `provisioning`. Repeated query
    /// values are emitted in sorted order.
    pub status: Option<Vec<String>>,
    /// Merchant payer identifier filter.
    pub external_id: Option<String>,
    /// Project filter.
    pub project_id: Option<String>,
}

impl PaymentChannelListParams {
    pub(crate) fn query_pairs(&self) -> Result<Vec<(String, String)>, crate::Error> {
        let mut values = Vec::new();
        push_option(&mut values, "limit", self.limit);
        push_string(&mut values, "cursor", self.cursor.as_deref());
        if let Some(statuses) = &self.status {
            if statuses.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "payment channel status filter cannot be empty".to_owned(),
                ));
            }
            values.extend(
                statuses
                    .iter()
                    .map(|status| ("status".to_owned(), status.clone())),
            );
        }
        push_string(&mut values, "external_id", self.external_id.as_deref());
        push_string(&mut values, "project_id", self.project_id.as_deref());
        Ok(values)
    }
}

/// Filters accepted by the payment-channel deposit feed.
///
/// The endpoint rejects unknown query fields outright, so this set is closed.
#[derive(Clone, Debug, Default)]
pub struct PaymentChannelDepositFeedParams {
    /// Maximum items returned by one page.
    pub limit: Option<u32>,
    /// Opaque cursor returned by the preceding page. This is how a poller
    /// resumes.
    pub cursor: Option<String>,
    /// Project filter.
    pub project_id: Option<String>,
    /// Channel filter.
    pub payment_channel_id: Option<String>,
    /// Inclusive Unix-seconds lower confirmation bound. This answers "start me
    /// from this point in time" on the FIRST poll only; afterwards resume from
    /// the cursor the feed returned, or whole spans get re-read or skipped.
    pub confirmed_from: Option<i64>,
}

impl PaymentChannelDepositFeedParams {
    pub(crate) fn query_pairs(&self) -> Vec<(String, String)> {
        let mut values = Vec::new();
        push_option(&mut values, "limit", self.limit);
        push_string(&mut values, "cursor", self.cursor.as_deref());
        push_string(&mut values, "project_id", self.project_id.as_deref());
        push_string(
            &mut values,
            "payment_channel_id",
            self.payment_channel_id.as_deref(),
        );
        push_option(&mut values, "confirmed_from", self.confirmed_from);
        values
    }
}

/// A page returned from a cursor list endpoint.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CursorPage<T> {
    /// Items in this page.
    pub items: Vec<T>,
    /// Opaque cursor for the next page.
    pub next_cursor: Option<String>,
}

/// Merchant balance for one currency.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Balance {
    /// Currency symbol.
    pub currency: String,
    /// Available dot-decimal amount.
    pub available: String,
}

/// Server clock response.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ServerTime {
    /// Current server time in Unix seconds.
    pub server_time: i64,
}

/// Public asset and network catalog returned by `GET /v1/catalog`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Catalog {
    /// Minimum invoice amount in USD as a decimal string.
    pub min_invoice_usd: String,
    /// Maximum invoice amount in USD as a decimal string.
    pub max_invoice_usd: String,
    /// Supported fiat currency codes.
    pub fiat_currencies: Vec<String>,
    /// Supported crypto asset and network pairs.
    pub items: Vec<CatalogItem>,
}

/// One crypto asset and network entry in [`Catalog`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CatalogItem {
    /// Crypto asset symbol, such as `USDT`.
    pub currency: String,
    /// Forward-compatible network code, such as `TRC20`.
    pub network: String,
    /// Numeric blockchain identifier.
    pub chain_id: i64,
    /// On-chain token decimal precision.
    pub token_decimals: u8,
    /// Maximum decimal places accepted for withdrawals of this asset.
    pub withdrawal_amount_precision: u8,
    /// Token contract address, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_address: Option<String>,
    /// Forward-compatible deposit availability status (`available`, `paused`, `unsupported`).
    pub deposit_status: String,
    /// Forward-compatible withdrawal availability status (`available`, `paused`, `unsupported`).
    pub withdrawal_status: String,
    /// Minimum deposit as a decimal string, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_deposit: Option<String>,
    /// Minimum withdrawal as a decimal string, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_withdrawal: Option<String>,
}

/// Optional repeatable filters for `GET /v1/rates`.
#[derive(Clone, Debug, Default)]
pub struct RatesParams {
    /// Repeatable crypto asset symbols to query.
    pub currency: Option<Vec<String>>,
    /// Repeatable fiat currency codes to query (defaults to `USD` server-side when omitted).
    pub fiat: Option<Vec<String>>,
}

impl RatesParams {
    pub(crate) fn query_pairs(&self) -> Result<Vec<(String, String)>, crate::Error> {
        let mut values = Vec::new();
        if let Some(currencies) = &self.currency {
            if currencies.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "rates currency filter cannot be empty".to_owned(),
                ));
            }
            values.extend(
                currencies
                    .iter()
                    .map(|currency| ("currency".to_owned(), currency.clone())),
            );
        }
        if let Some(fiats) = &self.fiat {
            if fiats.is_empty() {
                return Err(crate::Error::InvalidArgument(
                    "rates fiat filter cannot be empty".to_owned(),
                ));
            }
            values.extend(fiats.iter().map(|fiat| ("fiat".to_owned(), fiat.clone())));
        }
        Ok(values)
    }
}

/// Exchange rates returned by `GET /v1/rates`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Rates {
    /// Quoted exchange rates.
    pub items: Vec<RateItem>,
}

/// One crypto-to-fiat exchange rate entry in [`Rates`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RateItem {
    /// Crypto asset symbol.
    pub currency: String,
    /// Fiat currency code.
    pub fiat: String,
    /// Dot-decimal exchange rate.
    pub rate: String,
    /// Quote validity timestamp in Unix seconds.
    pub as_of: i64,
}

/// Payment methods and checkout configuration returned by
/// `GET /v1/projects/{project_id}/payment-methods`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProjectPaymentMethods {
    /// Project identifier.
    pub project_id: String,
    /// Whether these settings apply to the sandbox environment.
    pub is_test: bool,
    /// Minimum invoice amount in USD as a decimal string.
    pub min_invoice_usd: String,
    /// Maximum invoice amount in USD as a decimal string.
    pub max_invoice_usd: String,
    /// Maximum single deposit in USD as a decimal string, when configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deposit_usd: Option<String>,
    /// Whole-number customer-paid fee percentage (`0..=100`).
    pub customer_fee_percent: u8,
    /// Effective payment window duration in seconds.
    pub payment_window_seconds: i32,
    /// Enabled fiat currency codes.
    pub fiat_currencies: Vec<String>,
    /// Configured crypto payment methods for this project.
    pub items: Vec<ProjectPaymentMethodItem>,
}

/// One payment method entry in [`ProjectPaymentMethods`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProjectPaymentMethodItem {
    /// Crypto asset symbol.
    pub currency: String,
    /// Forward-compatible network code.
    pub network: String,
    /// Numeric blockchain identifier.
    pub chain_id: i64,
    /// On-chain token decimal precision.
    pub token_decimals: u8,
    /// Token contract address, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_address: Option<String>,
    /// Forward-compatible availability status (`available`, `paused`).
    pub status: String,
    /// Minimum deposit as a decimal string, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_deposit: Option<String>,
}

/// Effective withdrawal options and account limits returned by `GET /v1/withdrawals/options`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WithdrawalOptions {
    /// Whether these options apply to the sandbox environment.
    pub is_test: bool,
    /// Available and paused withdrawal pairs.
    pub items: Vec<WithdrawalOptionItem>,
    /// Active withdrawal limits and whitelist policy.
    pub limits: WithdrawalLimits,
}

/// One withdrawal currency and network option in [`WithdrawalOptions`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WithdrawalOptionItem {
    /// Crypto asset symbol.
    pub currency: String,
    /// Forward-compatible network code.
    pub network: String,
    /// Numeric blockchain identifier.
    pub chain_id: i64,
    /// On-chain token decimal precision.
    pub token_decimals: u8,
    /// Maximum decimal places accepted for withdrawals of this asset.
    pub withdrawal_amount_precision: u8,
    /// Forward-compatible availability status (`available`, `paused`).
    pub status: String,
    /// Minimum withdrawal amount as a decimal string, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_amount: Option<String>,
    /// Standard withdrawal fee as a decimal string, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee: Option<String>,
    /// Cold-destination withdrawal fee as a decimal string, when higher than `fee`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cold_destination_fee: Option<String>,
}

/// Merchant withdrawal limits returned in [`WithdrawalOptions`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WithdrawalLimits {
    /// Maximum single withdrawal in USD as a decimal string, when configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_amount_usd: Option<String>,
    /// Maximum concurrent active withdrawals, when bounded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_active: Option<i32>,
    /// Remaining concurrent withdrawal slots, when bounded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_slots: Option<i32>,
    /// Whether destination addresses must be whitelisted.
    pub whitelist_required: bool,
}

/// Input for statelessly estimating a withdrawal via `POST /v1/withdrawals/estimate`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EstimateWithdrawalRequest {
    /// Crypto asset symbol, such as `USDT`.
    pub currency: String,
    /// Network code, such as `TRC20`.
    pub network: String,
    /// Optional destination address to evaluate warm vs. cold fees and whitelist eligibility.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_address: Option<String>,
    /// Optional withdrawal principal amount as a decimal string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
}

/// Stateless withdrawal estimate returned by `POST /v1/withdrawals/estimate`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WithdrawalEstimate {
    /// Crypto asset symbol.
    pub currency: String,
    /// Forward-compatible network code.
    pub network: String,
    /// On-chain token decimal precision.
    pub token_decimals: u8,
    /// Maximum decimal places accepted for withdrawals of this asset.
    pub withdrawal_amount_precision: u8,
    /// Minimum withdrawal amount as a decimal string.
    pub min_amount: String,
    /// Estimated withdrawal fee as a decimal string.
    pub fee: String,
    /// Cold-destination fee as a decimal string, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cold_destination_fee: Option<String>,
    /// Forward-compatible destination state (`warm`, `cold`, `unknown`).
    pub destination_state: String,
    /// Whether the estimate used conservative blind cold pricing.
    pub priced_blind: bool,
    /// Whether the quote is binding (always `false` for stateless estimates).
    pub binding: bool,
    /// Estimation timestamp in Unix seconds.
    pub estimated_at: i64,
    /// Requested principal amount as a decimal string, when provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    /// Net amount delivered to the recipient as a decimal string, when `amount` was provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient_amount: Option<String>,
    /// Total balance debit (`amount + fee`) as a decimal string, when `amount` was provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_debit: Option<String>,
    /// Caller's available balance in this currency as a decimal string.
    pub available_balance: String,
    /// Whether `available_balance` covers `total_debit`, when `amount` was provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sufficient_balance: Option<bool>,
    /// Forward-compatible list of blocker error codes preventing creation.
    pub blockers: Vec<String>,
}

/// Invoice sandbox simulation stage.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceSimulationStage {
    /// Fully pay the invoice.
    Paid,
    /// Pay more than expected.
    Overpaid,
    /// Pay less than expected.
    Underpay,
    /// Cancel the invoice.
    Cancel,
    /// invoice-late-payment: pay the full amount after the deadline — the invoice keeps its
    /// terminal decision and receives the late-payment mark.
    PaidLate,
}

fn push_string(values: &mut Vec<(String, String)>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        values.push((key.to_owned(), value.to_owned()));
    }
}

fn push_option<T: ToString>(values: &mut Vec<(String, String)>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        values.push((key.to_owned(), value.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_unknown_statuses() {
        let status: InvoiceStatus = serde_json::from_str("\"future_status\"").unwrap();
        assert_eq!(status, InvoiceStatus::Unknown("future_status".to_owned()));
        assert_eq!(serde_json::to_string(&status).unwrap(), "\"future_status\"");
    }
}

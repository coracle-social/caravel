//! The billing ledger. Priced activity, renewals and overage become line items,
//! which are outstanding until an invoice claims them; together they are the
//! tenant's draft. A tenant is billed only while no invoice of theirs is open and
//! the draft comes to more than $1, so smaller balances and credits carry forward.
//! The invoice claims exactly the items it summed, and its amount never changes;
//! charges made while it is open wait on the draft.
//!
//! A payment ([`Bolt11`], [`Checkout`] or [`Intent`]) is started only against an
//! open invoice, under its row lock, and an invoice has at most one payable of each
//! kind. Collection pays open invoices oldest first, charging none past the first
//! that stays unpaid; once none is left open, the draft is billed and collected in
//! the same pass. Of the tenant's saved methods, one whose payment may still land
//! goes first, and no other is charged while it may: a card charge of unknown
//! outcome is replayed before the wallet is asked to pay, and while a Lightning
//! invoice the wallet was asked to pay, and didn't refuse, is still payable, the
//! card isn't charged. Otherwise the wallet is asked before the card is charged,
//! unless such a Lightning invoice expired unpaid, when the card goes first.
//!
//! A tenant whose oldest open invoice is past the grace period is churned, voiding
//! their open invoices and draft, but never while a payment on one may still land.
//! A pass settles what already landed before deciding, and expires any payable
//! Checkout session on Stripe. While a card charge is unsettled, whether in flight
//! or of unknown outcome until a later pass replays it, or a Lightning invoice is
//! still payable, the tenant isn't churned. The decision and the void are made
//! holding the tenant's lock and then their open invoices', so no payment starts
//! between them. Churn is delayed, never skipped: the first pass to find nothing in
//! flight churns.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum InvoiceMethod {
    Nwc,
    Stripe,
    /// A Lightning invoice paid out of band, such as by scanning its QR code.
    Oob,
    /// Comped: issued paid and never collected.
    Comp,
}

/// A fixed set of line items billed together. `period_start` and `period_end` are
/// the billing period it was billed in. It is open while `paid_at` and `voided_at`
/// are both null, paid once `paid_at` is set, and void once `voided_at` is.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Invoice {
    pub id: String,
    pub tenant_pubkey: String,
    /// The total owed, fixed when the invoice claims its line items.
    pub amount: i64,
    pub period_start: i64,
    pub period_end: i64,
    pub created_at: i64,
    pub paid_at: Option<i64>,
    pub voided_at: Option<i64>,
    /// When the manual-payment reminder DM was last sent for this invoice.
    pub notified_at: Option<i64>,
    /// How the invoice was paid, set when it is marked paid.
    pub method: Option<InvoiceMethod>,
}

impl Invoice {
    pub fn is_open(&self) -> bool {
        self.paid_at.is_none() && self.voided_at.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct InvoiceItem {
    pub id: String,
    /// The invoice that billed the item, or `None` while it is on the draft or if it
    /// was voided before being billed.
    pub invoice_id: Option<String>,
    /// The activity the item prices, or `None` for renewals and overage.
    pub activity_id: Option<String>,
    pub tenant_pubkey: String,
    pub relay_id: String,
    pub plan_id: String,
    pub amount: i64,
    pub description: String,
    pub created_at: i64,
    /// When the item was forgiven, because the tenant churned or came back, so it
    /// is never billed or carried into a later invoice.
    pub voided_at: Option<i64>,
}

/// A Lightning invoice the platform's wallet minted to pay an invoice, which can't
/// be withdrawn once minted. One is saved only while its invoice is open and has no
/// other payable one, so an invoice has at most one unsettled and unexpired.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Bolt11 {
    pub id: String,
    pub invoice_id: String,
    pub lnbc: String,
    pub msats: i64,
    pub created_at: i64,
    pub expires_at: i64,
    pub settled_at: Option<i64>,
    /// When the tenant's wallet was asked to pay it, set while its invoice is open
    /// and before the wallet is asked, and cleared once the wallet refuses. Until it
    /// expires, a payment from the wallet may still land on it.
    pub nwc_asked_at: Option<i64>,
}

/// A hosted Stripe Checkout session opened to pay an invoice on-session, so the
/// tenant can clear a 3D Secure challenge. `session_id` is Stripe's `cs_…` id and
/// `url` the hosted page. One is saved only while its invoice is open and has no
/// other payable one, so an invoice has at most one unsettled and unexpired.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Checkout {
    pub id: String,
    pub invoice_id: String,
    pub session_id: String,
    pub url: String,
    pub created_at: i64,
    /// When it stops being payable, brought forward if it is expired on Stripe early.
    pub expires_at: i64,
    pub settled_at: Option<i64>,
}

/// A write-ahead record of an off-session card charge on `payment_method_id`,
/// inserted while its invoice is open and before the Stripe call, and dropped once
/// Stripe refuses it; an invoice has at most one unsettled. The charge is
/// idempotent on `id`, so a retry after a lost settle or an unanswered call replays
/// the same PaymentIntent; `payment_intent_id` is the Stripe `pi_…` that settled it.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Intent {
    pub id: String,
    pub invoice_id: String,
    pub payment_method_id: String,
    pub payment_intent_id: Option<String>,
    pub created_at: i64,
    pub settled_at: Option<i64>,
}

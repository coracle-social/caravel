//! Reading the billing ledger.

use sqlx::{PgConnection, PgExecutor, Postgres, QueryBuilder};

use crate::tenants::{Bolt11, Checkout, Intent, Invoice, InvoiceItem};
use caravel_util::error::{Error, Result};

pub async fn get_invoice(db: impl PgExecutor<'_>, id: &str) -> Result<Option<Invoice>> {
    Ok(
        sqlx::query_as::<_, Invoice>("SELECT * FROM invoice WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

/// Read an invoice and lock its row until the transaction ends, if it is still
/// open, so a payment is started only on an open invoice and one at a time.
pub async fn lock_open_invoice(conn: &mut PgConnection, id: &str) -> Result<Option<Invoice>> {
    Ok(sqlx::query_as::<_, Invoice>(
        "SELECT * FROM invoice
         WHERE id = $1 AND paid_at IS NULL AND voided_at IS NULL
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?)
}

/// An invoice that must exist.
pub async fn require_invoice(db: impl PgExecutor<'_>, id: &str) -> Result<Invoice> {
    get_invoice(db, id)
        .await?
        .ok_or(Error::NotFound("invoice not found"))
}

/// A page of every invoice on the platform, newest first, starting after the
/// invoice `before` names.
pub async fn page_invoices(
    db: impl PgExecutor<'_>,
    before: Option<&str>,
    limit: i64,
) -> Result<Vec<Invoice>> {
    let mut query = QueryBuilder::<Postgres>::new("SELECT * FROM invoice");
    if let Some(before) = before {
        query
            .push(" WHERE (created_at, seq) < (SELECT created_at, seq FROM invoice WHERE id = ")
            .push_bind(before.to_string())
            .push(")");
    }
    query
        .push(" ORDER BY created_at DESC, seq DESC LIMIT ")
        .push_bind(limit);

    Ok(query.build_query_as::<Invoice>().fetch_all(db).await?)
}

pub async fn list_invoices_for_tenant(
    db: impl PgExecutor<'_>,
    tenant_pubkey: &str,
) -> Result<Vec<Invoice>> {
    Ok(sqlx::query_as::<_, Invoice>(
        "SELECT * FROM invoice WHERE tenant_pubkey = $1 ORDER BY created_at DESC, seq DESC",
    )
    .bind(tenant_pubkey)
    .fetch_all(db)
    .await?)
}

/// A tenant's open invoices, oldest first, the order collection pays them in. The
/// oldest one's `created_at` starts the grace period, and the tenant is billed only
/// while there are none.
pub async fn list_open_invoices_for_tenant(
    db: impl PgExecutor<'_>,
    tenant_pubkey: &str,
) -> Result<Vec<Invoice>> {
    Ok(sqlx::query_as::<_, Invoice>(
        "SELECT * FROM invoice
         WHERE tenant_pubkey = $1 AND paid_at IS NULL AND voided_at IS NULL
         ORDER BY created_at, seq",
    )
    .bind(tenant_pubkey)
    .fetch_all(db)
    .await?)
}

/// Read a tenant's open invoices, oldest first, and lock their rows until the
/// transaction ends, so no payment starts on one meanwhile. Take `lock_tenant`
/// first, in the order every transaction locking both takes them.
pub async fn lock_open_invoices_for_tenant(
    conn: &mut PgConnection,
    tenant_pubkey: &str,
) -> Result<Vec<Invoice>> {
    Ok(sqlx::query_as::<_, Invoice>(
        "SELECT * FROM invoice
         WHERE tenant_pubkey = $1 AND paid_at IS NULL AND voided_at IS NULL
         ORDER BY created_at, seq
         FOR UPDATE",
    )
    .bind(tenant_pubkey)
    .fetch_all(conn)
    .await?)
}

/// Whether a payment on an invoice may still land at `now`: an unsettled card
/// charge, or a Lightning invoice or Checkout session that is still payable.
pub async fn has_payment_in_flight(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    now: i64,
) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM intent WHERE invoice_id = $1 AND settled_at IS NULL)
             OR EXISTS (SELECT 1 FROM bolt11
                        WHERE invoice_id = $1 AND settled_at IS NULL AND expires_at > $2)
             OR EXISTS (SELECT 1 FROM checkout
                        WHERE invoice_id = $1 AND settled_at IS NULL AND expires_at > $2)",
    )
    .bind(invoice_id)
    .bind(now)
    .fetch_one(db)
    .await?)
}

/// The items billed on an invoice, oldest first.
pub async fn list_invoice_items_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
) -> Result<Vec<InvoiceItem>> {
    Ok(sqlx::query_as::<_, InvoiceItem>(
        "SELECT * FROM invoice_item WHERE invoice_id = $1 ORDER BY created_at, seq",
    )
    .bind(invoice_id)
    .fetch_all(db)
    .await?)
}

/// A tenant's outstanding items, oldest first: what the next invoice would claim.
pub async fn list_outstanding_invoice_items_for_tenant(
    db: impl PgExecutor<'_>,
    tenant_pubkey: &str,
) -> Result<Vec<InvoiceItem>> {
    Ok(sqlx::query_as::<_, InvoiceItem>(
        "SELECT * FROM invoice_item
         WHERE tenant_pubkey = $1 AND invoice_id IS NULL AND voided_at IS NULL
         ORDER BY created_at, seq",
    )
    .bind(tenant_pubkey)
    .fetch_all(db)
    .await?)
}

/// An invoice's latest Lightning invoice.
pub async fn get_bolt11_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
) -> Result<Option<Bolt11>> {
    Ok(sqlx::query_as::<_, Bolt11>(
        "SELECT * FROM bolt11 WHERE invoice_id = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(invoice_id)
    .fetch_optional(db)
    .await?)
}

/// An invoice's Lightning invoice that can still be paid, unsettled and unexpired
/// at `now`, which a new one must not be saved beside.
pub async fn get_payable_bolt11_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    now: i64,
) -> Result<Option<Bolt11>> {
    Ok(sqlx::query_as::<_, Bolt11>(
        "SELECT * FROM bolt11
         WHERE invoice_id = $1 AND settled_at IS NULL AND expires_at > $2
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(invoice_id)
    .bind(now)
    .fetch_optional(db)
    .await?)
}

/// An invoice's latest Checkout session, settled or not, so a session can still be
/// expired on Stripe after it was settled here.
pub async fn get_checkout_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
) -> Result<Option<Checkout>> {
    Ok(sqlx::query_as::<_, Checkout>(
        "SELECT * FROM checkout WHERE invoice_id = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(invoice_id)
    .fetch_optional(db)
    .await?)
}

/// An invoice's Checkout session that can still be paid, unsettled and unexpired
/// at `now`, which a new one must not be saved beside.
pub async fn get_payable_checkout_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    now: i64,
) -> Result<Option<Checkout>> {
    Ok(sqlx::query_as::<_, Checkout>(
        "SELECT * FROM checkout
         WHERE invoice_id = $1 AND settled_at IS NULL AND expires_at > $2
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(invoice_id)
    .bind(now)
    .fetch_optional(db)
    .await?)
}

/// An invoice's unsettled intent, whose charge may have gone through.
pub async fn get_pending_intent_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
) -> Result<Option<Intent>> {
    Ok(sqlx::query_as::<_, Intent>(
        "SELECT * FROM intent WHERE invoice_id = $1 AND settled_at IS NULL",
    )
    .bind(invoice_id)
    .fetch_optional(db)
    .await?)
}

/// An invoice's unsettled Checkout sessions, to expire once it is paid another way.
pub async fn list_pending_checkouts_for_invoice(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
) -> Result<Vec<Checkout>> {
    Ok(sqlx::query_as::<_, Checkout>(
        "SELECT * FROM checkout WHERE invoice_id = $1 AND settled_at IS NULL ORDER BY created_at DESC",
    )
    .bind(invoice_id)
    .fetch_all(db)
    .await?)
}

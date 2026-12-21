//! Writing the billing ledger.

use sqlx::{PgConnection, PgExecutor};

use super::super::queries;
use crate::tenants::BillingPeriod;
use crate::tenants::{Bolt11, Checkout, Intent, Invoice, InvoiceItem, InvoiceMethod};
use caravel_util::error::Result;

/// Bill a tenant's outstanding items onto a new invoice for exactly what they come
/// to, unless an invoice of theirs is open or they come to no more than the minimum
/// an invoice is cut for. A comped invoice is issued paid. Run it in the caller's
/// transaction, holding the lock `lock_tenant` takes, so no invoice opens beside an
/// open one and no item is billed twice.
pub async fn bill_outstanding_items(
    conn: &mut PgConnection,
    tenant_pubkey: &str,
    period: &BillingPeriod,
    comped: bool,
    now: i64,
) -> Result<Option<Invoice>> {
    if !queries::billing::list_open_invoices_for_tenant(&mut *conn, tenant_pubkey)
        .await?
        .is_empty()
    {
        return Ok(None);
    }

    let items =
        queries::billing::list_outstanding_invoice_items_for_tenant(&mut *conn, tenant_pubkey)
            .await?;
    let total: i64 = items.iter().map(|item| item.amount).sum();

    // Up to $1 carries forward, so a small credit can't drop an invoice under Stripe's $0.50.
    if total <= 100 {
        return Ok(None);
    }

    let (paid_at, method) = if comped {
        (Some(now), Some(InvoiceMethod::Comp))
    } else {
        (None, None)
    };

    let invoice = sqlx::query_as::<_, Invoice>(
        "INSERT INTO invoice (id, tenant_pubkey, amount, period_start, period_end, created_at, paid_at, method)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(tenant_pubkey)
    .bind(total)
    .bind(period.start)
    .bind(period.end)
    .bind(now)
    .bind(paid_at)
    .bind(method)
    .fetch_one(&mut *conn)
    .await?;

    let item_ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    sqlx::query("UPDATE invoice_item SET invoice_id = $1 WHERE id = ANY($2)")
        .bind(&invoice.id)
        .bind(&item_ids)
        .execute(&mut *conn)
        .await?;

    Ok(Some(invoice))
}

/// Mark an invoice paid, but only while it is open, so a late payment never flips
/// a voided invoice to paid or overwrites how a paid one was paid.
pub async fn mark_invoice_paid(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    method: InvoiceMethod,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE invoice SET method = $1, paid_at = $2
         WHERE id = $3 AND paid_at IS NULL AND voided_at IS NULL",
    )
    .bind(method)
    .bind(now)
    .bind(invoice_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn mark_invoice_notified(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE invoice SET notified_at = $1 WHERE id = $2")
        .bind(now)
        .bind(invoice_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Void a tenant's open invoices and every line item not on a paid invoice,
/// forgiving the balance so a credit can't bleed into a later invoice either.
pub async fn void_open_invoices_for_tenant(
    conn: &mut PgConnection,
    tenant_pubkey: &str,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE invoice SET voided_at = $1
         WHERE tenant_pubkey = $2 AND paid_at IS NULL AND voided_at IS NULL",
    )
    .bind(now)
    .bind(tenant_pubkey)
    .execute(&mut *conn)
    .await?;

    // After voiding the invoices, so their items count as not on a paid invoice.
    sqlx::query(
        "UPDATE invoice_item SET voided_at = $1
         WHERE tenant_pubkey = $2 AND voided_at IS NULL
           AND (invoice_id IS NULL OR invoice_id IN (SELECT id FROM invoice WHERE paid_at IS NULL))",
    )
    .bind(now)
    .bind(tenant_pubkey)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_invoice_item(db: impl PgExecutor<'_>, item: &InvoiceItem) -> Result<()> {
    sqlx::query(
        "INSERT INTO invoice_item
            (id, invoice_id, activity_id, tenant_pubkey, relay_id, plan_id, amount, description, created_at, voided_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(&item.id)
    .bind(&item.invoice_id)
    .bind(&item.activity_id)
    .bind(&item.tenant_pubkey)
    .bind(&item.relay_id)
    .bind(&item.plan_id)
    .bind(item.amount)
    .bind(&item.description)
    .bind(item.created_at)
    .bind(item.voided_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_bolt11(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    lnbc: &str,
    msats: i64,
    expires_at: i64,
    now: i64,
) -> Result<Bolt11> {
    Ok(sqlx::query_as::<_, Bolt11>(
        "INSERT INTO bolt11 (id, invoice_id, lnbc, msats, created_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(invoice_id)
    .bind(lnbc)
    .bind(msats)
    .bind(now)
    .bind(expires_at)
    .fetch_one(db)
    .await?)
}

/// Stamp a Lightning invoice settled, keeping an earlier stamp.
pub async fn mark_bolt11_settled(db: impl PgExecutor<'_>, bolt11_id: &str, now: i64) -> Result<()> {
    sqlx::query("UPDATE bolt11 SET settled_at = $1 WHERE id = $2 AND settled_at IS NULL")
        .bind(now)
        .bind(bolt11_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Stamp a Lightning invoice asked of the tenant's wallet, saying whether it wasn't
/// already, so its wallet is asked to pay it once at a time.
pub async fn mark_bolt11_nwc_asked(
    db: impl PgExecutor<'_>,
    bolt11_id: &str,
    now: i64,
) -> Result<bool> {
    let marked =
        sqlx::query("UPDATE bolt11 SET nwc_asked_at = $1 WHERE id = $2 AND nwc_asked_at IS NULL")
            .bind(now)
            .bind(bolt11_id)
            .execute(db)
            .await?;
    Ok(marked.rows_affected() == 1)
}

/// Clear a Lightning invoice's stamp once the tenant's wallet refused to pay it.
pub async fn clear_bolt11_nwc_asked(db: impl PgExecutor<'_>, bolt11_id: &str) -> Result<()> {
    sqlx::query("UPDATE bolt11 SET nwc_asked_at = NULL WHERE id = $1")
        .bind(bolt11_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn insert_checkout(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    session_id: &str,
    url: &str,
    expires_at: i64,
    now: i64,
) -> Result<Checkout> {
    Ok(sqlx::query_as::<_, Checkout>(
        "INSERT INTO checkout (id, invoice_id, session_id, url, created_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(invoice_id)
    .bind(session_id)
    .bind(url)
    .bind(now)
    .bind(expires_at)
    .fetch_one(db)
    .await?)
}

/// Stamp a Checkout session settled, keeping an earlier stamp.
pub async fn mark_checkout_settled(
    db: impl PgExecutor<'_>,
    checkout_id: &str,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE checkout SET settled_at = $1 WHERE id = $2 AND settled_at IS NULL")
        .bind(now)
        .bind(checkout_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Stamp a Checkout session expired at `now`, once it was expired on Stripe early.
pub async fn mark_checkout_expired(
    db: impl PgExecutor<'_>,
    checkout_id: &str,
    now: i64,
) -> Result<()> {
    sqlx::query("UPDATE checkout SET expires_at = $1 WHERE id = $2 AND expires_at > $1")
        .bind(now)
        .bind(checkout_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The invoice's unsettled intent, or a new one charging `payment_method_id`. An
/// existing intent keeps its payment method, so a retry re-confirms the same charge.
/// Run it holding the lock `lock_open_invoice` takes, so a paid invoice gets none.
pub async fn ensure_pending_intent(
    db: impl PgExecutor<'_>,
    invoice_id: &str,
    payment_method_id: &str,
    now: i64,
) -> Result<Intent> {
    Ok(sqlx::query_as::<_, Intent>(
        "INSERT INTO intent (id, invoice_id, payment_method_id, created_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (invoice_id) WHERE settled_at IS NULL
           DO UPDATE SET payment_method_id = intent.payment_method_id
         RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(invoice_id)
    .bind(payment_method_id)
    .bind(now)
    .fetch_one(db)
    .await?)
}

/// Stamp an intent settled by the PaymentIntent that confirmed it, keeping an
/// earlier stamp.
pub async fn mark_intent_settled(
    db: impl PgExecutor<'_>,
    intent_id: &str,
    payment_intent_id: &str,
    now: i64,
) -> Result<()> {
    sqlx::query(
        "UPDATE intent SET settled_at = $1, payment_intent_id = $2 WHERE id = $3 AND settled_at IS NULL",
    )
    .bind(now)
    .bind(payment_intent_id)
    .bind(intent_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Drop an intent whose charge didn't go through, so the next attempt starts on the
/// tenant's current payment method.
pub async fn delete_intent(db: impl PgExecutor<'_>, intent_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM intent WHERE id = $1")
        .bind(intent_id)
        .execute(db)
        .await?;
    Ok(())
}

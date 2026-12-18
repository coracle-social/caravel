//! Reading invoices and what they charge for, and billing the draft.

use caravel_billing::tenants::BillingPeriod;
use caravel_billing::tenants::Tenant;
use caravel_billing::tenants::{Invoice, InvoiceItem};
use caravel_util::error::Result;

use crate::Core;

// --- Invoices ---

/// The invoice with `id`, or a 404.
pub async fn require_invoice(core: &Core, id: &str) -> Result<Invoice> {
    caravel_billing::tenants::queries::billing::require_invoice(core.db.pool(), id).await
}

/// A page of every invoice on the platform, newest first.
pub async fn page_invoices(core: &Core, before: Option<&str>, limit: i64) -> Result<Vec<Invoice>> {
    caravel_billing::tenants::queries::billing::page_invoices(core.db.pool(), before, limit).await
}

/// A tenant's invoices, newest first.
pub async fn list_invoices_for_tenant(core: &Core, tenant_pubkey: &str) -> Result<Vec<Invoice>> {
    caravel_billing::tenants::queries::billing::list_invoices_for_tenant(
        core.db.pool(),
        tenant_pubkey,
    )
    .await
}

/// The line items of an invoice.
pub async fn list_invoice_items(core: &Core, invoice_id: &str) -> Result<Vec<InvoiceItem>> {
    caravel_billing::tenants::queries::billing::list_invoice_items_for_invoice(
        core.db.pool(),
        invoice_id,
    )
    .await
}

/// The line items a tenant owes for that no invoice has claimed.
pub async fn list_outstanding_items(core: &Core, tenant_pubkey: &str) -> Result<Vec<InvoiceItem>> {
    caravel_billing::tenants::queries::billing::list_outstanding_invoice_items_for_tenant(
        core.db.pool(),
        tenant_pubkey,
    )
    .await
}

/// The draft, as an unsaved invoice summing the tenant's outstanding items in the
/// period they would be billed in now, or `None` when nothing is outstanding.
pub async fn get_draft_invoice(core: &Core, tenant: &Tenant) -> Result<Option<Invoice>> {
    let now = core.clock.now();
    let Some(period) = BillingPeriod::at(tenant.billing_anchor, now) else {
        return Ok(None);
    };

    let items =
        caravel_billing::tenants::queries::billing::list_outstanding_invoice_items_for_tenant(
            core.db.pool(),
            &tenant.pubkey,
        )
        .await?;
    if items.is_empty() {
        return Ok(None);
    }

    Ok(Some(Invoice {
        id: "draft".to_string(),
        tenant_pubkey: tenant.pubkey.clone(),
        amount: items.iter().map(|item| item.amount).sum(),
        period_start: period.start,
        period_end: period.end,
        created_at: now,
        paid_at: None,
        voided_at: None,
        notified_at: None,
        method: None,
    }))
}

// --- Billing ---

/// Bill the tenant's draft in the current period, unless an invoice of theirs is
/// open or the draft comes to $1 or less. Admins' invoices are cut, so the ledger
/// shows their usage, but issued paid.
pub(super) async fn bill_draft(core: &Core, tenant: &Tenant) -> Result<Option<Invoice>> {
    let now = core.clock.now();
    let Some(period) = BillingPeriod::at(tenant.billing_anchor, now) else {
        return Ok(None);
    };

    let comped = core.config.is_admin(&tenant.pubkey);
    core.db
        .with_tx(async |conn| {
            caravel_billing::tenants::queries::lock_tenant(conn, &tenant.pubkey).await?;
            caravel_billing::tenants::commands::billing::bill_outstanding_items(
                conn,
                &tenant.pubkey,
                &period,
                comped,
                now,
            )
            .await
        })
        .await
}

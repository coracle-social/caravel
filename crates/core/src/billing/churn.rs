//! Pausing the relays of a tenant who does not pay.

use caravel_billing::relays::ActivityType;
use caravel_billing::relays::RelayStatus;
use caravel_billing::tenants::Invoice;
use caravel_billing::tenants::Tenant;
use caravel_util::bus::Change;
use caravel_util::error::{Error, Result};

use crate::Core;

use super::GRACE_PERIOD_SECS;
use super::collect::settle_payments;

const CHURN_DM: &str = "Your relay subscription is past due, so your relays have been paused. You can restore service any time by adding a payment method from your dashboard:";

// --- Churn ---

/// Where an attempt to churn a tenant left them.
enum Churn {
    /// This attempt churned them, pausing these relays.
    Churned(Vec<String>),
    /// Another pass churned them first.
    AlreadyChurned,
    /// Nothing is past due any more, or a payment may still land, so a later pass
    /// decides.
    Waiting,
}

/// Churn a tenant whose oldest open invoice is past the grace period: pause their
/// relays, void what they owe, and DM them once. `invoices` are their open invoices
/// once what already landed on them is settled. Churn never voids an invoice while
/// a payment on it may still land: Checkout sessions are expired on Stripe first,
/// and while a card charge is unsettled or a Lightning invoice is still payable,
/// the tenant isn't churned this pass. Churn is delayed, never skipped: the first
/// pass to find nothing in flight churns. Returns whether the tenant is churned, in
/// which case collection is skipped.
pub(super) async fn maybe_churn_tenant(
    core: &Core,
    tenant: &Tenant,
    invoices: &[Invoice],
) -> Result<bool> {
    let now = core.clock.now();
    if !is_past_due(invoices, now) {
        return Ok(false);
    }

    if tenant.churned_at.is_some() {
        return Ok(true);
    }

    for invoice in invoices {
        if !withdraw_checkout(core, tenant, invoice).await? {
            return Ok(false);
        }
    }

    match churn_tenant(core, &tenant.pubkey).await? {
        Churn::Churned(relay_ids) => {
            for relay_id in relay_ids {
                core.bus.publish(Change::RelayChanged { relay_id });
            }
            let message = format!("{CHURN_DM}\n\n{}", tenant.return_url);
            if let Err(error) = core.robot.send_dm(&tenant.pubkey, &message, now).await {
                tracing::error!(tenant = %tenant.pubkey, error = %error, "failed to send churn DM");
            }
            Ok(true)
        }
        Churn::AlreadyChurned => Ok(true),
        Churn::Waiting => Ok(false),
    }
}

/// Whether the oldest of a tenant's open invoices is past the grace period.
fn is_past_due(invoices: &[Invoice], now: i64) -> bool {
    invoices
        .first()
        .is_some_and(|oldest| now - oldest.created_at >= GRACE_PERIOD_SECS)
}

/// Expire an open invoice's payable Checkout session on Stripe ahead of voiding the
/// invoice, saying whether it is left with none. A session Stripe won't expire, as
/// one the tenant just completed, is settled instead if it was paid.
async fn withdraw_checkout(core: &Core, tenant: &Tenant, invoice: &Invoice) -> Result<bool> {
    let now = core.clock.now();
    let Some(checkout) =
        caravel_billing::tenants::queries::billing::get_payable_checkout_for_invoice(
            core.db.pool(),
            &invoice.id,
            now,
        )
        .await?
    else {
        return Ok(true);
    };

    if let Err(error) = core
        .stripe
        .expire_checkout_session(&checkout.session_id)
        .await
    {
        tracing::warn!(invoice = %invoice.id, checkout = %checkout.id, error = %error, "could not expire checkout session before churn");
        settle_payments(core, tenant, invoice).await?;
        return Ok(false);
    }

    caravel_billing::tenants::commands::billing::mark_checkout_expired(
        core.db.pool(),
        &checkout.id,
        now,
    )
    .await?;
    Ok(true)
}

/// Churn a tenant who is still past due with no payment in flight on any open
/// invoice: set their churn marker, mark their active relays delinquent, and void
/// their unpaid invoices, atomically. The tenant's lock is taken, then their open
/// invoices', so no payment can start between the check and the void.
async fn churn_tenant(core: &Core, tenant_pubkey: &str) -> Result<Churn> {
    let now = core.clock.now();
    core.db
        .with_tx(async |conn| {
            let locked =
                caravel_billing::tenants::queries::lock_tenant(conn, tenant_pubkey).await?;
            if locked.churned_at.is_some() {
                return Ok(Churn::AlreadyChurned);
            }

            let invoices =
                caravel_billing::tenants::queries::billing::lock_open_invoices_for_tenant(
                    conn,
                    tenant_pubkey,
                )
                .await?;
            if !is_past_due(&invoices, now) {
                return Ok(Churn::Waiting);
            }
            for invoice in &invoices {
                if caravel_billing::tenants::queries::billing::has_payment_in_flight(
                    &mut *conn,
                    &invoice.id,
                    now,
                )
                .await?
                {
                    return Ok(Churn::Waiting);
                }
            }

            caravel_billing::tenants::commands::set_tenant_churned_at(
                &mut *conn,
                tenant_pubkey,
                Some(now),
            )
            .await?;

            let mut paused = Vec::new();
            for relay in
                caravel_billing::relays::queries::list_relays_for_tenant(&mut *conn, tenant_pubkey)
                    .await?
            {
                if relay.is_served() {
                    caravel_billing::relays::commands::activity::record_status_change(
                        conn,
                        &relay,
                        RelayStatus::Delinquent,
                        ActivityType::MarkRelayDelinquent,
                        now,
                    )
                    .await?;
                    paused.push(relay.id);
                }
            }

            caravel_billing::tenants::commands::billing::void_open_invoices_for_tenant(
                conn,
                tenant_pubkey,
                now,
            )
            .await?;
            Ok::<_, Error>(Churn::Churned(paused))
        })
        .await
}

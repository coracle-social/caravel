//! Collecting an open invoice: the tenant's wallet and card on file, then a
//! reminder, and the Stripe and wallet calls each needs.

use caravel_billing::tenants::Tenant;
use caravel_billing::tenants::{Bolt11, Checkout, Invoice, InvoiceMethod};
use caravel_util::error::{Error, Result};
use caravel_util::stripe::Charge;
use caravel_util::wallet::Payment;

use crate::Core;

use super::{Collection, reactivate_tenant};

/// Hold the manual-payment DM until an open invoice is at least this old, since a
/// fresh invoice is shown to the tenant in-app first.
const FRESH_INVOICE_DM_GRACE_SECS: i64 = 24 * 60 * 60;

const MANUAL_PAYMENT_DM_INTERVAL_SECS: i64 = 12 * 24 * 60 * 60;

const MANUAL_PAYMENT_DM: &str = "Payment is due for your relay subscription. Open the link below to review the invoice and pay by Lightning or card:";

// --- Payments ---

/// Where an attempt to pay an invoice by one of the tenant's saved methods left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Attempt {
    Paid,
    /// Not paid, so another method may be charged.
    Unpaid,
    /// Not paid yet, but a payment on it may still land, so no other is charged.
    Pending,
}

/// Settle what already landed on an open invoice, a Lightning invoice or a Checkout
/// session the tenant paid, saying whether it is paid. When one's state can't be
/// read this fails, so the pass stops rather than charge or churn on a guess.
pub(super) async fn settle_payments(
    core: &Core,
    tenant: &Tenant,
    invoice: &Invoice,
) -> Result<bool> {
    let now = core.clock.now();
    if let Some(bolt11) = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?
        && bolt11.settled_at.is_none()
        && core.wallet.is_settled(&bolt11.lnbc, now).await?
    {
        core.db
            .with_tx(async |conn| {
                caravel_billing::tenants::commands::billing::mark_bolt11_settled(
                    &mut *conn, &bolt11.id, now,
                )
                .await?;
                caravel_billing::tenants::commands::billing::mark_invoice_paid(
                    &mut *conn,
                    &invoice.id,
                    InvoiceMethod::Oob,
                    now,
                )
                .await
            })
            .await?;
        return cleanup_pending_payments(core, invoice).await.map(|()| true);
    }

    if let Some(checkout) = caravel_billing::tenants::queries::billing::get_checkout_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?
        && checkout.settled_at.is_none()
        && core.stripe.is_checkout_paid(&checkout.session_id).await?
    {
        core.db
            .with_tx(async |conn| {
                caravel_billing::tenants::commands::set_tenant_stripe_error(
                    &mut *conn,
                    &tenant.pubkey,
                    None,
                )
                .await?;
                caravel_billing::tenants::commands::billing::mark_checkout_settled(
                    &mut *conn,
                    &checkout.id,
                    now,
                )
                .await?;
                caravel_billing::tenants::commands::billing::mark_invoice_paid(
                    &mut *conn,
                    &invoice.id,
                    InvoiceMethod::Stripe,
                    now,
                )
                .await
            })
            .await?;
        return cleanup_pending_payments(core, invoice).await.map(|()| true);
    }

    Ok(false)
}

/// Collect an open invoice whose landed payments were settled as far as
/// `collection` goes, saying whether it is paid. A failed charge's error is stored
/// on the tenant; a refused one leaves the next method to be charged, while one
/// that may still land stops the charging there, as an invoice another pass paid
/// meanwhile does.
pub(super) async fn collect_invoice(
    core: &Core,
    tenant: &Tenant,
    invoice: &Invoice,
    collection: Collection,
) -> Result<bool> {
    if collection == Collection::Settle {
        return Ok(false);
    }

    if charge_saved_methods(core, tenant, invoice).await? {
        return cleanup_pending_payments(core, invoice).await.map(|()| true);
    }

    if collection == Collection::ChargeAndRemind
        && let Err(error) = send_payment_reminder(core, tenant, invoice).await
    {
        tracing::error!(tenant = %tenant.pubkey, error = %error, "failed to send manual payment DM");
    }

    Ok(false)
}

/// Charge an invoice to the tenant's saved methods, saying whether one paid it. A
/// method whose payment may still land goes first, and no other is charged while
/// it may: a card charge of unknown outcome is replayed before the wallet is asked,
/// and a payment from the wallet that may still land on the invoice's latest
/// Lightning invoice holds back the card until that expires unpaid. Otherwise the
/// wallet goes first, unless such a Lightning invoice expired unpaid, so a wallet
/// that never answers can't hold the card back for good. A pending charge is
/// replayed on the card it was made on, even one the tenant has since removed, so
/// its outcome is always learned.
async fn charge_saved_methods(core: &Core, tenant: &Tenant, invoice: &Invoice) -> Result<bool> {
    let now = core.clock.now();
    let latest = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?;
    // The tenant's wallet was asked to pay it and didn't refuse.
    let asked =
        latest.filter(|bolt11| bolt11.nwc_asked_at.is_some() && bolt11.settled_at.is_none());
    if asked.as_ref().is_some_and(|bolt11| now < bolt11.expires_at) {
        return Ok(false);
    }

    let intent = caravel_billing::tenants::queries::billing::get_pending_intent_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?;
    let card_first = intent.is_some() || asked.is_some();
    let card = match intent {
        Some(intent) => Some(intent.payment_method_id),
        None => tenant.stripe_payment_method_id.clone(),
    };

    let by_card = async || match &card {
        Some(payment_method_id) => pay_with_card(core, tenant, invoice, payment_method_id).await,
        None => Ok(Attempt::Unpaid),
    };
    let by_wallet = async || match &tenant.nwc_url {
        Some(nwc_url) => pay_with_nwc(core, tenant, nwc_url, invoice).await,
        None => Ok(Attempt::Unpaid),
    };

    let attempt = if card_first {
        match by_card().await? {
            Attempt::Unpaid => by_wallet().await?,
            attempt => attempt,
        }
    } else {
        match by_wallet().await? {
            Attempt::Unpaid => by_card().await?,
            attempt => attempt,
        }
    };
    Ok(attempt == Attempt::Paid)
}

/// Pay an invoice from the tenant's wallet, whose url is stored encrypted, saying
/// where that left it. The Lightning invoice is stamped asked while the invoice is
/// locked open, before the wallet is asked, so a pass that finds it closed asks
/// nothing and one that finds it already asked, or a card charge unsettled, waits
/// on that payment. Only the platform's wallet, which issued the Lightning invoice,
/// can say a payment arrived, and when it can't be asked this fails. A payment the
/// wallet refused can't land, so its stamp is cleared and the card may be tried;
/// any other may still land until the Lightning invoice expires. Only a failure of
/// the tenant's wallet is stored on the tenant; the platform's wallet failing to
/// make the Lightning invoice is logged instead.
pub(super) async fn pay_with_nwc(
    core: &Core,
    tenant: &Tenant,
    encrypted_nwc_url: &str,
    invoice: &Invoice,
) -> Result<Attempt> {
    let tenant_wallet = match core
        .config
        .platform_key
        .decrypt(encrypted_nwc_url)
        .and_then(|nwc_url| core.wallet.connect(&nwc_url))
    {
        Ok(wallet) => wallet,
        Err(error) => {
            caravel_billing::tenants::commands::set_tenant_nwc_error(
                core.db.pool(),
                &tenant.pubkey,
                Some(&error.to_string()),
            )
            .await?;
            return Ok(Attempt::Unpaid);
        }
    };

    let bolt11 = match ensure_bolt11_for_invoice(core, invoice).await {
        Ok(bolt11) => bolt11,
        Err(Error::Conflict {
            code: "invoice-not-open",
            ..
        }) => return paid_or_unpaid(core, &invoice.id).await,
        Err(error) => {
            tracing::error!(invoice = %invoice.id, error = %error, "failed to make a lightning invoice");
            return Ok(Attempt::Unpaid);
        }
    };
    let now = core.clock.now();

    let asking = core
        .db
        .with_tx(async |conn| {
            if caravel_billing::tenants::queries::billing::lock_open_invoice(conn, &invoice.id)
                .await?
                .is_none()
            {
                return Ok(None);
            }
            if caravel_billing::tenants::queries::billing::get_pending_intent_for_invoice(
                &mut *conn,
                &invoice.id,
            )
            .await?
            .is_some()
            {
                return Ok(Some(false));
            }
            caravel_billing::tenants::commands::billing::mark_bolt11_nwc_asked(
                &mut *conn, &bolt11.id, now,
            )
            .await
            .map(Some)
        })
        .await?;
    match asking {
        None => return paid_or_unpaid(core, &invoice.id).await,
        // Another pass asked first, or started a card charge, and that payment may still land.
        Some(false) => return Ok(Attempt::Pending),
        Some(true) => {}
    }

    let payment = tenant_wallet.pay_invoice(&bolt11.lnbc, now).await;
    if let Ok(Payment::Refused(_)) = &payment {
        caravel_billing::tenants::commands::billing::clear_bolt11_nwc_asked(
            core.db.pool(),
            &bolt11.id,
        )
        .await?;
    }

    // Even a refused payment is looked up, since the tenant may have paid the same Lightning invoice by hand.
    if !core.wallet.is_settled(&bolt11.lnbc, now).await? {
        // An invoice paid meanwhile, as by a Checkout page, is no failure of the wallet's.
        if is_invoice_paid(core, &invoice.id).await? {
            return Ok(Attempt::Paid);
        }
        let (error, attempt) = match payment {
            Ok(Payment::Refused(reason)) => (reason, Attempt::Unpaid),
            Ok(Payment::Sent) => (
                "it said it paid, but no payment arrived".to_string(),
                Attempt::Pending,
            ),
            Err(error) => (error.to_string(), Attempt::Pending),
        };
        caravel_billing::tenants::commands::set_tenant_nwc_error(
            core.db.pool(),
            &tenant.pubkey,
            Some(&error),
        )
        .await?;
        return Ok(attempt);
    }

    core.db
        .with_tx(async |conn| {
            caravel_billing::tenants::commands::set_tenant_nwc_error(
                &mut *conn,
                &tenant.pubkey,
                None,
            )
            .await?;
            caravel_billing::tenants::commands::billing::mark_bolt11_settled(
                &mut *conn, &bolt11.id, now,
            )
            .await?;
            caravel_billing::tenants::commands::billing::mark_invoice_paid(
                &mut *conn,
                &invoice.id,
                InvoiceMethod::Nwc,
                now,
            )
            .await
        })
        .await?;
    Ok(Attempt::Paid)
}

/// Paid if another payment paid the invoice meanwhile, and otherwise unpaid.
async fn paid_or_unpaid(core: &Core, invoice_id: &str) -> Result<Attempt> {
    Ok(if is_invoice_paid(core, invoice_id).await? {
        Attempt::Paid
    } else {
        Attempt::Unpaid
    })
}

/// Charge an invoice to the tenant's saved card, saying where that left it. The
/// charge is written ahead while the invoice is locked open, so a pass that finds
/// it closed charges nothing, one that finds a payment from the tenant's wallet
/// that may still land waits on it, and every other pass replays the one pending
/// charge. A charge Stripe refused is dropped, so another method may be charged and
/// the next pass charges afresh; one whose outcome is unknown may still land, so it
/// stays for a later pass to replay. Either error is stored on the tenant.
pub(super) async fn pay_with_card(
    core: &Core,
    tenant: &Tenant,
    invoice: &Invoice,
    payment_method_id: &str,
) -> Result<Attempt> {
    let now = core.clock.now();
    let charging = core
        .db
        .with_tx(async |conn| {
            if caravel_billing::tenants::queries::billing::lock_open_invoice(conn, &invoice.id)
                .await?
                .is_none()
            {
                return Ok(None);
            }
            if caravel_billing::tenants::queries::billing::get_payable_bolt11_for_invoice(
                &mut *conn,
                &invoice.id,
                now,
            )
            .await?
            .is_some_and(|bolt11| bolt11.nwc_asked_at.is_some())
            {
                return Ok(Some(None));
            }
            caravel_billing::tenants::commands::billing::ensure_pending_intent(
                &mut *conn,
                &invoice.id,
                payment_method_id,
                now,
            )
            .await
            .map(|intent| Some(Some(intent)))
        })
        .await?;
    let intent = match charging {
        None => return paid_or_unpaid(core, &invoice.id).await,
        // A payment from the tenant's wallet may still land.
        Some(None) => return Ok(Attempt::Pending),
        Some(Some(intent)) => intent,
    };

    let charge = core
        .stripe
        .create_payment_intent(
            &tenant.stripe_customer_id,
            &intent.payment_method_id,
            &intent.id,
            &invoice.id,
            invoice.amount,
        )
        .await;
    let payment_intent_id = match charge {
        Ok(Charge::Succeeded(id)) => id,
        // Nothing was charged, so the next pass makes a new attempt on the tenant's current card.
        Ok(Charge::Refused(reason)) => {
            caravel_billing::tenants::commands::billing::delete_intent(core.db.pool(), &intent.id)
                .await?;
            caravel_billing::tenants::commands::set_tenant_stripe_error(
                core.db.pool(),
                &tenant.pubkey,
                Some(&reason),
            )
            .await?;
            return Ok(Attempt::Unpaid);
        }
        // It may have gone through, so the attempt stays for the next pass to replay.
        Err(error) => {
            caravel_billing::tenants::commands::set_tenant_stripe_error(
                core.db.pool(),
                &tenant.pubkey,
                Some(&error.to_string()),
            )
            .await?;
            return Ok(Attempt::Pending);
        }
    };

    let now = core.clock.now();
    core.db
        .with_tx(async |conn| {
            caravel_billing::tenants::commands::set_tenant_stripe_error(
                &mut *conn,
                &tenant.pubkey,
                None,
            )
            .await?;
            // The invoice before the intent, the order a pass starting a charge locks them in.
            caravel_billing::tenants::commands::billing::mark_invoice_paid(
                &mut *conn,
                &invoice.id,
                InvoiceMethod::Stripe,
                now,
            )
            .await?;
            caravel_billing::tenants::commands::billing::mark_intent_settled(
                &mut *conn,
                &intent.id,
                &payment_intent_id,
                now,
            )
            .await
        })
        .await?;
    Ok(Attempt::Paid)
}

/// Whether an invoice is paid by now, for a payment that found it closed or saw no
/// payment arrive to say how collecting it ended.
async fn is_invoice_paid(core: &Core, invoice_id: &str) -> Result<bool> {
    Ok(
        caravel_billing::tenants::queries::billing::get_invoice(core.db.pool(), invoice_id)
            .await?
            .is_some_and(|invoice| invoice.paid_at.is_some()),
    )
}

/// DM the tenant a link to pay the invoice by hand, once it has had a day to be
/// seen in-app and at most every twelve days.
pub(super) async fn send_payment_reminder(
    core: &Core,
    tenant: &Tenant,
    invoice: &Invoice,
) -> Result<()> {
    let now = core.clock.now();

    if now - invoice.created_at < FRESH_INVOICE_DM_GRACE_SECS {
        return Ok(());
    }

    if invoice
        .notified_at
        .is_some_and(|at| now - at < MANUAL_PAYMENT_DM_INTERVAL_SECS)
    {
        return Ok(());
    }

    let payment_url = format!("{}?invoice={}", tenant.return_url, invoice.id);
    let message = format!("{MANUAL_PAYMENT_DM}\n\n{payment_url}");
    core.robot.send_dm(&tenant.pubkey, &message, now).await?;

    caravel_billing::tenants::commands::billing::mark_invoice_notified(
        core.db.pool(),
        &invoice.id,
        now,
    )
    .await
}

/// Expire an invoice's pending Checkout sessions once it is paid, so the tenant
/// can't pay twice. Lightning invoices can't be withdrawn.
pub(super) async fn cleanup_pending_payments(core: &Core, invoice: &Invoice) -> Result<()> {
    for checkout in caravel_billing::tenants::queries::billing::list_pending_checkouts_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?
    {
        if let Err(error) = core
            .stripe
            .expire_checkout_session(&checkout.session_id)
            .await
        {
            tracing::debug!(invoice = %invoice.id, checkout = %checkout.id, error = %error, "could not expire checkout session");
        }
    }

    Ok(())
}

/// A payable Lightning invoice for an open invoice, or the settled one that paid it.
/// An unexpired unsettled one is reused, but handed out only once the invoice is
/// confirmed open under its lock, since the caller's copy may be stale; a paid or
/// voided invoice gets no payable one. An expired one is only replaced once the
/// platform's wallet says it went unpaid; if it was paid, the invoice is settled and
/// it is returned. A new one is saved only while the invoice is still open and has
/// no payable one, so callers racing all get the one saved; one that isn't saved is
/// never shown.
pub async fn ensure_bolt11_for_invoice(core: &Core, invoice: &Invoice) -> Result<Bolt11> {
    let now = core.clock.now();
    let existing = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?;

    if let Some(settled) = &existing
        && settled.settled_at.is_some()
    {
        return Ok(settled.clone());
    }

    if !invoice.is_open() {
        return Err(Error::conflict("invoice-not-open", "invoice is not open"));
    }

    if let Some(existing) = existing {
        if now < existing.expires_at {
            return core
                .db
                .with_tx(async |conn| {
                    if caravel_billing::tenants::queries::billing::lock_open_invoice(
                        conn,
                        &invoice.id,
                    )
                    .await?
                    .is_none()
                    {
                        return Err(Error::conflict("invoice-not-open", "invoice is not open"));
                    }
                    Ok(existing.clone())
                })
                .await;
        }

        // Only the latest is ever looked up again, so a payment on this one would be lost.
        if core.wallet.is_settled(&existing.lnbc, now).await? {
            core.db
                .with_tx(async |conn| {
                    caravel_billing::tenants::commands::billing::mark_bolt11_settled(
                        &mut *conn,
                        &existing.id,
                        now,
                    )
                    .await?;
                    caravel_billing::tenants::commands::billing::mark_invoice_paid(
                        &mut *conn,
                        &invoice.id,
                        InvoiceMethod::Oob,
                        now,
                    )
                    .await
                })
                .await?;
            cleanup_pending_payments(core, invoice).await?;
            return Ok(Bolt11 {
                settled_at: Some(now),
                ..existing
            });
        }
    }

    let expiry: i64 = 3600;
    let msats = core.bitcoin.usd_cents_to_msats(invoice.amount).await?;
    let lnbc = core
        .wallet
        .make_invoice(msats, "Relay subscription payment", expiry as u64, now)
        .await?;

    core.db
        .with_tx(async |conn| {
            if caravel_billing::tenants::queries::billing::lock_open_invoice(conn, &invoice.id)
                .await?
                .is_none()
            {
                return Err(Error::conflict("invoice-not-open", "invoice is not open"));
            }
            if let Some(payable) =
                caravel_billing::tenants::queries::billing::get_payable_bolt11_for_invoice(
                    &mut *conn,
                    &invoice.id,
                    now,
                )
                .await?
            {
                return Ok(payable);
            }
            caravel_billing::tenants::commands::billing::insert_bolt11(
                &mut *conn,
                &invoice.id,
                &lnbc,
                msats as i64,
                now + expiry,
                now,
            )
            .await
        })
        .await
}

/// A hosted Checkout session for an open invoice, reusing a pending unexpired one
/// so repeated clicks land on one page. Stripe sends the tenant back to
/// `return_url` on success or cancel, where reconciling settles the payment. A new
/// one is saved only while the invoice is still open and has no payable one, so
/// callers racing all get the one saved; one that isn't saved is expired.
pub async fn ensure_checkout_for_invoice(
    core: &Core,
    tenant: &Tenant,
    invoice: &Invoice,
    return_url: &str,
) -> Result<Checkout> {
    let now = core.clock.now();

    if !invoice.is_open() {
        return Err(Error::conflict("invoice-not-open", "invoice is not open"));
    }

    if let Some(existing) = caravel_billing::tenants::queries::billing::get_checkout_for_invoice(
        core.db.pool(),
        &invoice.id,
    )
    .await?
        && now < existing.expires_at
    {
        if existing.settled_at.is_some() {
            return Err(Error::conflict(
                "checkout-settled",
                "a checkout has already been settled for this invoice",
            ));
        }
        return Ok(existing);
    }

    let session = core
        .stripe
        .create_checkout_session(
            &tenant.stripe_customer_id,
            &invoice.id,
            invoice.amount,
            return_url,
            return_url,
        )
        .await?;

    let saved = core
        .db
        .with_tx(async |conn| {
            if caravel_billing::tenants::queries::billing::lock_open_invoice(conn, &invoice.id)
                .await?
                .is_none()
            {
                return Ok(None);
            }
            if let Some(payable) =
                caravel_billing::tenants::queries::billing::get_payable_checkout_for_invoice(
                    &mut *conn,
                    &invoice.id,
                    now,
                )
                .await?
            {
                return Ok(Some(payable));
            }
            caravel_billing::tenants::commands::billing::insert_checkout(
                &mut *conn,
                &invoice.id,
                &session.id,
                &session.url,
                session.expires_at,
                now,
            )
            .await
            .map(Some)
        })
        .await?;

    if saved
        .as_ref()
        .is_none_or(|checkout| checkout.session_id != session.id)
        && let Err(error) = core.stripe.expire_checkout_session(&session.id).await
    {
        tracing::error!(invoice = %invoice.id, session = %session.id, error = %error, "could not expire an unsaved checkout session");
    }

    saved.ok_or_else(|| Error::conflict("invoice-not-open", "invoice is not open"))
}

/// Settle an open invoice the tenant says they paid, by Lightning or on a Checkout
/// page, without charging them.
pub async fn settle_invoice(core: &Core, tenant: &Tenant, invoice: &Invoice) -> Result<()> {
    if !invoice.is_open() {
        return Ok(());
    }
    settle_payments(core, tenant, invoice).await.map(drop)
}

/// A Stripe billing portal where the tenant manages their saved cards.
pub async fn open_billing_portal(
    core: &Core,
    tenant: &Tenant,
    return_url: Option<&str>,
) -> Result<String> {
    Ok(core
        .stripe
        .create_billing_portal_session(&tenant.stripe_customer_id, return_url)
        .await?)
}

/// Refresh the tenant's cached payment method from Stripe, returning it, or the
/// cached one if Stripe can't be read. A card a churned tenant saved brings them
/// back, as new activity does.
pub(super) async fn sync_stripe_customer(core: &Core, tenant: &Tenant) -> Option<String> {
    let result: Result<Option<String>> = async {
        let payment_method_id = core
            .stripe
            .get_saved_payment_method(&tenant.stripe_customer_id)
            .await?;

        if payment_method_id != tenant.stripe_payment_method_id {
            // Before the card is stored, so a failure here is retried on the next sync.
            if tenant.churned_at.is_some() && payment_method_id.is_some() {
                reactivate_tenant(core, &tenant.pubkey).await?;
            }
            caravel_billing::tenants::commands::set_tenant_stripe_payment_method(
                core.db.pool(),
                &tenant.pubkey,
                payment_method_id.as_deref(),
            )
            .await?;
        }

        Ok(payment_method_id)
    }
    .await;

    result.unwrap_or_else(|error| {
        tracing::error!(tenant = %tenant.pubkey, error = ?error, "failed to sync payment method");
        tenant.stripe_payment_method_id.clone()
    })
}

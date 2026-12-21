//! End-to-end tests of the billing model across several billing periods. Each
//! test replays a tenant's months by pinning the clock, acting, and reconciling
//! the way the hourly loop does, then checks the resulting invoices.
//!
//! Every expected amount is written out with its derivation rather than
//! recomputed through the proration code, so a test fails if that code changes.
//! Tenants anchored on 2026-01-07 bill in periods of 31, 28, 31, then 30 days.

mod common;

use std::time::Duration;

use anyhow::Result;
use caravel_billing::relays::RelayStatus;
use caravel_billing::relays::{PLAN_BASIC, PLAN_GROWTH};
use caravel_billing::tenants::InvoiceMethod;
use caravel_core::billing::Collection;
use caravel_core::{Core, billing, hosting, testing};
use caravel_util::error::Error;
use caravel_util::wallet::Wallet;
use caravel_util::wallet::testing::{FakeLightning, Payer};
use common::bitcoin::FakeBitcoin;
use common::stripe::FakeStripe;
use common::*;

#[tokio::test]
async fn a_mid_period_relay_pays_its_slice_then_renews_in_full() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500]);

    // 16 of the period's 31 days remain: 500 * 16/31 = 258.06.
    travel(&core, day(2026, 1, 22));
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 258]);

    // Both relays were active when the period turned, so both renew in full.
    travel(&core, day(2026, 2, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 258, 1000]);

    // Mid-period, nothing is due.
    travel(&core, day(2026, 2, 20));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 258, 1000]);

    // However many times billing runs at the turn, it renews once.
    travel(&core, day(2026, 3, 7));
    for _ in 0..3 {
        reconcile_and_pay(&core, &tenant).await?;
    }
    assert_eq!(
        invoice_amounts(&core, &tenant).await?,
        vec![500, 258, 1000, 1000]
    );

    let starts: Vec<i64> = invoices(&core, &tenant)
        .await?
        .iter()
        .map(|i| i.period_start)
        .collect();
    assert_eq!(
        starts,
        vec![
            day(2026, 1, 7),
            day(2026, 1, 7),
            day(2026, 2, 7),
            day(2026, 3, 7)
        ]
    );

    Ok(())
}

#[tokio::test]
async fn proration_rounds_to_the_nearest_whole_day() -> Result<()> {
    let core = core().await;
    let hour = 60 * 60;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // 30 days 13 hours left rounds up to all 31, so a relay added in the
    // first half-day of a period pays the full month, not a few cents short.
    travel(&core, day(2026, 1, 7) + 11 * hour);
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // 15 days 11 hours left rounds down to 15: 500 * 15/31 = 241.94.
    travel(&core, day(2026, 1, 22) + 13 * hour);
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 500, 242]);

    Ok(())
}

#[tokio::test]
async fn an_upgrade_bills_the_difference_and_renews_at_the_new_price() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // Growth for the remaining 16/31 less the Basic already paid for it:
    // 2500 * 16/31 = 1290.32 and 500 * 16/31 = 258.06, so 1290 - 258.
    travel(&core, day(2026, 1, 22));
    change_plan(&core, &relay.id, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 1032]);

    let upgrade = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, upgrade).await?,
        vec![("Plan changed from Basic to Growth".to_string(), 1032)]
    );

    travel(&core, day(2026, 2, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(
        invoice_amounts(&core, &tenant).await?,
        vec![500, 1032, 2500]
    );

    Ok(())
}

#[tokio::test]
async fn a_downgrade_credit_carries_forward_until_it_is_spent() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500]);

    // A downgrade credits 258 - 1290, and a negative balance cuts no invoice.
    travel(&core, day(2026, 1, 22));
    change_plan(&core, &relay.id, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -1032);

    // Each Basic renewal draws the credit down, still cutting no invoice.
    travel(&core, day(2026, 2, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -532);

    travel(&core, day(2026, 3, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -32);
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500]);

    // The third renewal exceeds the remaining credit: 500 - 32.
    travel(&core, day(2026, 4, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500, 468]);
    assert_eq!(outstanding(&core, &tenant).await?, 0);

    let settled = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, settled).await?,
        vec![
            ("Plan changed from Growth to Basic".to_string(), -1032),
            ("Subscription renewal".to_string(), 500),
            ("Subscription renewal".to_string(), 500),
            ("Subscription renewal".to_string(), 500),
        ]
    );

    Ok(())
}

#[tokio::test]
async fn a_deactivated_relay_is_credited_and_stops_renewing() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // The unused 16/31 comes back: 2500 * 16/31 = 1290.32.
    travel(&core, day(2026, 1, 22));
    deactivate_relay(&core, &relay.id).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -1290);

    // Inactive at both turns, so it renews at neither.
    for turn in [day(2026, 2, 7), day(2026, 3, 7)] {
        travel(&core, turn);
        reconcile_and_pay(&core, &tenant).await?;
        assert_eq!(outstanding(&core, &tenant).await?, -1290);
    }
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500]);

    // Back on with 28 of 31 days left: 2500 * 28/31 = 2258.06, less the
    // credit still on the ledger.
    travel(&core, day(2026, 3, 10));
    activate_relay(&core, &relay.id).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500, 968]);

    let returned = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, returned).await?,
        vec![
            ("Relay deactivated".to_string(), -1290),
            ("Relay reactivated".to_string(), 2258),
        ]
    );

    Ok(())
}

// A double submit, or any request on a stale copy of the relay, is judged on the
// relay as it is now.
#[tokio::test]
async fn a_stale_relay_is_paused_and_purged_with_one_credit() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let stale = create_relay(&core, &tenant, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;

    travel(&core, day(2026, 1, 22));
    hosting::deactivate_relay(&core, &stale).await?;
    assert!(matches!(
        hosting::deactivate_relay(&core, &stale).await,
        Err(Error::Conflict {
            code: "relay-is-inactive",
            ..
        })
    ));

    // Purged while inactive, so there is nothing more to refund.
    hosting::purge_relay(&core, &stale).await?;
    assert!(matches!(
        hosting::purge_relay(&core, &stale).await,
        Err(Error::Conflict {
            code: "relay-is-purged",
            ..
        })
    ));

    // Only the pause's 16/31 comes back: 2500 * 16/31 = 1290.32.
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -1290);

    Ok(())
}

#[tokio::test]
async fn a_paused_relays_plan_change_is_priced_when_it_comes_back() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // The pause credits 500 * 16/31 = 258.06, and the upgrade while paused nothing.
    travel(&core, day(2026, 1, 22));
    deactivate_relay(&core, &relay.id).await?;
    change_plan(&core, &relay.id, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -258);

    // Back on Growth for 11 of 31 days: 2500 * 11/31 = 887.10, less the credit.
    travel(&core, day(2026, 1, 27));
    activate_relay(&core, &relay.id).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 629]);

    let returned = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, returned).await?,
        vec![
            ("Relay deactivated".to_string(), -258),
            ("Relay reactivated".to_string(), 887),
        ]
    );

    Ok(())
}

// Deleting a tenant settles their billing as a ban does, but doesn't keep them out.
#[tokio::test]
async fn a_deleted_tenant_is_forgiven_and_may_come_back() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_GROWTH).await?;
    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![2500]);

    travel(&core, day(2026, 1, 22));
    hosting::delete_tenant(&core, &tenant).await?;
    assert!(get_relay(&core, &relay.id).await?.is_purged());
    assert_eq!(get_tenant(&core, &tenant).await?.banned_at, None);
    assert!(
        invoices(&core, &tenant)
            .await?
            .iter()
            .all(|invoice| invoice.voided_at.is_some())
    );

    // The purge's credit for the unused 16/31 waits on the ledger, as after a
    // ban: 2500 * 16/31 = 1290.32.
    reconcile(&core, &tenant).await?;
    assert_eq!(outstanding(&core, &tenant).await?, -1290);

    create_relay(&core, &tenant, "free").await?;
    Ok(())
}

#[tokio::test]
async fn overage_is_billed_in_arrears_at_the_tier_the_period_closed_on() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // Storage is a level and bills its peak; the A/V clock only climbs and
    // bills the participant hours it covered.
    travel(&core, day(2026, 1, 10));
    record_usage(&core, &relay, 0.8, 0.0).await?;
    travel(&core, day(2026, 1, 20));
    record_usage(&core, &relay, 3.2, 20.0).await?;
    travel(&core, day(2026, 2, 1));
    record_usage(&core, &relay, 2.1, 40.0).await?;

    // Nothing is metered until the period closes.
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500]);

    // At Basic's rates: a 3.2 GB peak is 4 GB, 3 past the 1 included, at
    // $2 each; 40 participant hours is 10 past the 30 included, at $0.10
    // each. Billed
    // on the same invoice as the renewal for the month ahead.
    travel(&core, day(2026, 2, 7));
    for _ in 0..3 {
        reconcile_and_pay(&core, &tenant).await?;
    }
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 1200]);

    let arrears = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, arrears).await?,
        vec![
            (
                "A/V call overage (10 participant hours past the 30 included)".to_string(),
                100
            ),
            (
                "Storage overage (3 GB past the 1 included)".to_string(),
                600
            ),
            ("Subscription renewal".to_string(), 500),
        ]
    );

    // Upgrade mid-period: 25 of 28 days left, so 2500 * 25/28 = 2232.14
    // less 500 * 25/28 = 446.43.
    travel(&core, day(2026, 2, 10));
    change_plan(&core, &relay.id, PLAN_GROWTH).await?;
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(
        invoice_amounts(&core, &tenant).await?,
        vec![500, 1200, 1786]
    );

    // The clock is measured from the last reading before the period (40
    // participant hours on Feb 1), so this period covered 440 - 40 = 400.
    travel(&core, day(2026, 2, 15));
    record_usage(&core, &relay, 12.5, 440.0).await?;

    // The period started on Basic but closed on Growth, so Growth's rates
    // and allowances apply: a 12.5 GB peak is 13 GB, 3 past the 10
    // included, at $0.75; 400 participant hours is 100 past the 300
    // included, at $0.04.
    travel(&core, day(2026, 3, 7));
    reconcile_and_pay(&core, &tenant).await?;
    assert_eq!(
        invoice_amounts(&core, &tenant).await?,
        vec![500, 1200, 1786, 3125]
    );

    let closed_on_growth = &invoices(&core, &tenant).await?[3];
    assert_eq!(
        line_items(&core, closed_on_growth).await?,
        vec![
            (
                "A/V call overage (100 participant hours past the 300 included)".to_string(),
                400
            ),
            (
                "Storage overage (3 GB past the 10 included)".to_string(),
                225
            ),
            ("Subscription renewal".to_string(), 2500),
        ]
    );

    Ok(())
}

// A tenant has one open invoice at most, so a charge made while one is open waits
// on the draft until it is paid.
#[tokio::test]
async fn a_charge_waits_on_the_draft_while_an_invoice_is_open() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    // 28 of the period's 31 days remain: 500 * 28/31 = 451.61.
    travel(&core, day(2026, 1, 10));
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500]);
    assert_eq!(outstanding(&core, &tenant).await?, 452);

    // Paid by hand, the open invoice no longer holds the draft back.
    pay_invoices(&core, &tenant).await?;
    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 452]);
    assert_eq!(outstanding(&core, &tenant).await?, 0);

    Ok(())
}

#[tokio::test]
async fn an_unpaid_invoice_churns_at_the_end_of_grace_and_a_return_forgives_it() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let first = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let unpaid = invoices(&core, &tenant).await?[0].id.clone();

    // A second short of the 7-day grace period, the tenant is left alone.
    travel(&core, day(2026, 1, 14) - 1);
    reconcile(&core, &tenant).await?;
    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &first.id).await?.status,
        RelayStatus::Active
    );

    // At the end of grace, the relays pause and the balance is forgiven.
    travel(&core, day(2026, 1, 14));
    reconcile(&core, &tenant).await?;
    assert_eq!(
        get_tenant(&core, &tenant).await?.churned_at,
        Some(day(2026, 1, 14))
    );
    assert_eq!(
        get_relay(&core, &first.id).await?.status,
        RelayStatus::Delinquent
    );
    assert!(invoices(&core, &tenant).await?[0].voided_at.is_some());

    // A delinquent relay isn't renewed.
    travel(&core, day(2026, 2, 7));
    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500]);

    // Coming back restores the paused relay alongside the new one, each
    // charged for 25 of 28 days: 500 * 25/28 = 446.43. The forgiven
    // invoice stays void.
    travel(&core, day(2026, 2, 10));
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &first.id).await?.status,
        RelayStatus::Active
    );
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 892]);

    let forgiven = invoices(&core, &tenant)
        .await?
        .into_iter()
        .find(|i| i.id == unpaid);
    let forgiven = forgiven.expect("the unpaid invoice is kept");
    assert!(forgiven.voided_at.is_some() && forgiven.paid_at.is_none());

    let comeback = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, comeback).await?,
        vec![
            ("New relay created".to_string(), 446),
            ("Relay reactivated".to_string(), 446),
        ]
    );

    Ok(())
}

// A churned tenant who connects a wallet is back, and the rest of the period is
// charged at the next reconcile: 500 * 18/31 = 290.32.
#[tokio::test]
async fn a_churned_tenant_who_connects_a_wallet_is_back() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    travel(&core, day(2026, 1, 14));
    reconcile(&core, &tenant).await?;
    assert!(get_tenant(&core, &tenant).await?.churned_at.is_some());

    travel(&core, day(2026, 1, 20));
    let nwc_url = "nostr+walletconnect://wallet?relay=wss://relay.test&secret=00";
    hosting::set_tenant_nwc_url(&core, &tenant, nwc_url).await?;
    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &relay.id).await?.status,
        RelayStatus::Active
    );

    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 290]);
    let comeback = &invoices(&core, &tenant).await?[1];
    assert_eq!(
        line_items(&core, comeback).await?,
        vec![("Relay reactivated".to_string(), 290)]
    );

    Ok(())
}

// A card saved in the billing portal brings a churned tenant back, whichever pass
// first sees it: the tenant's own reconcile, or the hourly one.
#[tokio::test]
async fn a_churned_tenant_who_saves_a_card_is_back() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let (by_hand, hourly) = (create_tenant(&core).await?, create_tenant(&core).await?);
    for tenant in [&by_hand, &hourly] {
        create_relay(&core, tenant, PLAN_BASIC).await?;
        reconcile(&core, tenant).await?;
    }

    travel(&core, day(2026, 1, 14));
    for tenant in [&by_hand, &hourly] {
        reconcile(&core, tenant).await?;
        let churned = get_tenant(&core, tenant).await?;
        assert!(churned.churned_at.is_some());
        stripe.save_card(&churned.stripe_customer_id, "pm_new");
    }

    travel(&core, day(2026, 1, 20));
    billing::reconcile_tenant(
        &core,
        &get_tenant(&core, &by_hand).await?,
        Collection::Settle,
    )
    .await?;
    let pass = get_tenant(&core, &hourly).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    reconcile(&core, &hourly).await?;

    for tenant in [&by_hand, &hourly] {
        let back = get_tenant(&core, tenant).await?;
        assert_eq!(back.churned_at, None);
        assert_eq!(back.stripe_payment_method_id.as_deref(), Some("pm_new"));
        assert_eq!(invoice_amounts(&core, tenant).await?, vec![500, 290]);
    }

    Ok(())
}

// The hourly pass reads every tenant before reconciling them, so it can hold one
// from before another pass brought them back.
#[tokio::test]
async fn a_pass_holding_a_churned_tenant_leaves_their_comeback_alone() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    travel(&core, day(2026, 1, 14));
    reconcile(&core, &tenant).await?;
    let churned = get_tenant(&core, &tenant).await?;
    assert!(churned.churned_at.is_some());

    // Back with a new relay, each charged for 18 of 31 days: 500 * 18/31 = 290.32.
    travel(&core, day(2026, 1, 20));
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 580]);
    let comeback = invoices(&core, &tenant).await?[1].id.clone();

    create_relay(&core, &tenant, PLAN_BASIC).await?;
    billing::reconcile_subscription(&core, &churned, Collection::Settle).await?;

    let comeback = invoices(&core, &tenant)
        .await?
        .into_iter()
        .find(|invoice| invoice.id == comeback)
        .expect("the comeback's invoice is kept");
    assert!(comeback.voided_at.is_none());

    Ok(())
}

// A card charge started just before the grace period runs out may still go
// through, so the pass that crosses the line leaves the invoice open for it.
#[tokio::test]
async fn a_card_charge_in_flight_when_grace_runs_out_pays_the_invoice() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );

    travel(&core, day(2026, 1, 14) - 1);
    let pass = get_tenant(&core, &tenant).await?;
    let (arrived, release) = stripe.hold_next_charge();
    let collect = async {
        billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
        Ok::<_, anyhow::Error>(())
    };
    let hourly = async {
        arrived
            .await
            .expect("the tenant's collect charges their card");
        travel(&core, day(2026, 1, 14));
        reconcile(&core, &tenant).await?;
        assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
        release.send(()).expect("the charge awaits Stripe");
        Ok(())
    };
    futures_util::future::try_join(collect, hourly).await?;

    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );
    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &relay.id).await?.status,
        RelayStatus::Active
    );

    Ok(())
}

// A Lightning invoice the tenant was shown can be paid until it expires, so the pass
// that crosses the grace line waits on it. Paid within the hour, the payment is
// recorded and the tenant stays; left to expire, a later pass churns them.
#[tokio::test]
async fn a_payable_lightning_invoice_holds_churn_back_until_it_expires() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let (payer, lapser) = (create_tenant(&core).await?, create_tenant(&core).await?);
    for tenant in [&payer, &lapser] {
        create_relay(&core, tenant, PLAN_BASIC).await?;
        reconcile(&core, tenant).await?;
    }

    // Each Lightning invoice expires an hour later, 50 minutes past the grace line.
    travel(&core, day(2026, 1, 14) - 600);
    let mut shown = Vec::new();
    for tenant in [&payer, &lapser] {
        let open = invoices(&core, tenant).await?[0].clone();
        shown.push(billing::ensure_bolt11_for_invoice(&core, &open).await?);
    }

    travel(&core, day(2026, 1, 14));
    for tenant in [&payer, &lapser] {
        reconcile(&core, tenant).await?;
        assert_eq!(get_tenant(&core, tenant).await?.churned_at, None);
        assert!(invoices(&core, tenant).await?[0].voided_at.is_none());
    }

    travel(&core, day(2026, 1, 14) + 1800);
    lightning.settle(&shown[0].lnbc);
    reconcile(&core, &payer).await?;
    assert_eq!(
        invoices(&core, &payer).await?[0].method,
        Some(InvoiceMethod::Oob)
    );

    travel(&core, day(2026, 1, 14) + 3000);
    for tenant in [&payer, &lapser] {
        reconcile(&core, tenant).await?;
    }
    assert_eq!(get_tenant(&core, &payer).await?.churned_at, None);
    assert_eq!(
        get_tenant(&core, &lapser).await?.churned_at,
        Some(day(2026, 1, 14) + 3000)
    );
    assert!(invoices(&core, &lapser).await?[0].voided_at.is_some());

    Ok(())
}

// A Lightning invoice paid just before it expired, with no pass between, can no
// longer be paid when the pass that crosses the grace line runs, so that pass
// settles it before deciding churn.
#[tokio::test]
async fn a_payment_that_landed_before_grace_ran_out_is_settled_before_churn() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    let relay = create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    travel(&core, day(2026, 1, 14) - 3600);
    let open = invoices(&core, &tenant).await?[0].clone();
    let shown = billing::ensure_bolt11_for_invoice(&core, &open).await?;
    lightning.settle(&shown.lnbc);

    travel(&core, day(2026, 1, 14));
    reconcile(&core, &tenant).await?;

    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Oob)
    );
    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &relay.id).await?.status,
        RelayStatus::Active
    );

    Ok(())
}

// A Checkout page, unlike a Lightning invoice, can be withdrawn, so the pass that
// crosses the grace line expires it on Stripe before churning the tenant.
#[tokio::test]
async fn a_pending_checkout_is_expired_before_its_tenant_is_churned() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    travel(&core, day(2026, 1, 13));
    let open = invoices(&core, &tenant).await?[0].clone();
    billing::ensure_checkout_for_invoice(
        &core,
        &get_tenant(&core, &tenant).await?,
        &open,
        "http://app.relay.test/account",
    )
    .await?;

    travel(&core, day(2026, 1, 14));
    reconcile(&core, &tenant).await?;

    assert_eq!(stripe.last_session().status, "expired");
    assert!(get_tenant(&core, &tenant).await?.churned_at.is_some());
    assert!(invoices(&core, &tenant).await?[0].voided_at.is_some());

    Ok(())
}

// A charge whose outcome is unknown holds churn back until a pass replays it, which
// it does on the card the charge was made on even once the tenant has removed it,
// so churn is only ever delayed.
#[tokio::test]
async fn a_charge_of_unknown_outcome_is_replayed_after_its_card_is_removed() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;

    // Stripe's answer to the charge was lost, and the card is gone, so a replay is declined.
    let open = invoices(&core, &tenant).await?[0].clone();
    caravel_billing::tenants::commands::billing::ensure_pending_intent(
        core.db.pool(),
        &open.id,
        "pm_removed",
        core.clock.now(),
    )
    .await?;
    stripe.set_decline_charges(true);

    travel(&core, day(2026, 1, 14));
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    assert_eq!(stripe.charges(), 1);
    assert_eq!(get_tenant(&core, &tenant).await?.churned_at, None);

    travel(&core, day(2026, 1, 14) + 3600);
    reconcile(&core, &tenant).await?;
    assert_eq!(
        get_tenant(&core, &tenant).await?.churned_at,
        Some(day(2026, 1, 14) + 3600)
    );

    Ok(())
}

#[tokio::test]
async fn a_31st_anchor_renews_once_a_month_through_short_months() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 31));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile_and_pay(&core, &tenant).await?;

    // Month-adds from the 31st clamp to the last day of short months. Billing
    // runs the day before and the day of each turn, and renews only on the turn.
    for (eve, turn) in [
        (day(2026, 2, 27), day(2026, 2, 28)),
        (day(2026, 3, 30), day(2026, 3, 31)),
        (day(2026, 4, 29), day(2026, 4, 30)),
    ] {
        travel(&core, eve);
        reconcile_and_pay(&core, &tenant).await?;
        travel(&core, turn);
        reconcile_and_pay(&core, &tenant).await?;
    }

    let periods: Vec<(i64, i64)> = invoices(&core, &tenant)
        .await?
        .iter()
        .map(|i| (i.period_start, i.period_end))
        .collect();

    // There are four periods, and each ends where the next begins.
    assert_eq!(
        periods,
        vec![
            (day(2026, 1, 31), day(2026, 2, 28)),
            (day(2026, 2, 28), day(2026, 3, 31)),
            (day(2026, 3, 31), day(2026, 4, 30)),
            (day(2026, 4, 30), day(2026, 5, 31)),
        ]
    );
    assert_eq!(
        invoice_amounts(&core, &tenant).await?,
        vec![500, 500, 500, 500]
    );

    Ok(())
}

#[tokio::test]
async fn operators_are_invoiced_but_never_collected_or_churned() -> Result<()> {
    let core = core().await;
    let operator = admin_pubkey(&core);

    travel(&core, day(2026, 1, 7));
    testing::insert_tenant(&core, &operator).await;
    let relay = create_relay(&core, &operator, PLAN_BASIC).await?;
    reconcile(&core, &operator).await?;

    travel(&core, day(2026, 2, 7));
    reconcile(&core, &operator).await?;

    // Past the grace period, the operator still owes nothing.
    travel(&core, day(2026, 2, 28));
    reconcile(&core, &operator).await?;

    assert_eq!(invoice_amounts(&core, &operator).await?, vec![500, 500]);
    for invoice in invoices(&core, &operator).await? {
        assert!(invoice.paid_at.is_some());
        assert_eq!(invoice.method, Some(InvoiceMethod::Comp));
    }
    assert_eq!(get_tenant(&core, &operator).await?.churned_at, None);
    assert_eq!(
        get_relay(&core, &relay.id).await?.status,
        RelayStatus::Active
    );

    Ok(())
}

// Only an invoice's latest Lightning invoice is looked up again, so neither a paid
// one nor an expired one that may have been paid is replaced.
#[tokio::test]
async fn a_lightning_invoice_that_may_have_been_paid_isnt_replaced() -> Result<()> {
    let core = core().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();

    // The test wallet can't be reached, so the expired one can't be judged unpaid.
    let now = core.clock.now();
    let expired = caravel_billing::tenants::commands::billing::insert_bolt11(
        core.db.pool(),
        &open.id,
        "lnbc-expired",
        0,
        now,
        now,
    )
    .await?;
    travel(&core, now + 1);
    let error = billing::ensure_bolt11_for_invoice(&core, &open)
        .await
        .expect_err("an unjudged expired invoice isn't replaced");
    assert!(error.to_string().contains("lookup invoice"), "{error}");

    // A caller still holding the invoice open is given the settled one back.
    pay_invoices(&core, &tenant).await?;
    let paid = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &open.id,
    )
    .await?;
    let paid = paid.expect("the invoice has a Lightning invoice");
    assert_ne!(paid.id, expired.id);
    assert_eq!(
        billing::ensure_bolt11_for_invoice(&core, &open).await?.id,
        paid.id
    );

    // And so is one reading it paid.
    let closed = billing::require_invoice(&core, &open.id).await?;
    assert_eq!(
        billing::ensure_bolt11_for_invoice(&core, &closed).await?.id,
        paid.id
    );

    Ok(())
}

// A caller holding an invoice it read open, as a billing pass does, gets no
// Lightning invoice once another method paid it, so the tenant can't pay twice.
#[tokio::test]
async fn a_lightning_invoice_isnt_made_for_an_invoice_paid_meanwhile() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();

    caravel_billing::tenants::commands::billing::mark_invoice_paid(
        core.db.pool(),
        &open.id,
        InvoiceMethod::Stripe,
        core.clock.now(),
    )
    .await?;
    let error = billing::ensure_bolt11_for_invoice(&core, &open)
        .await
        .expect_err("a paid invoice gets no new Lightning invoice");
    assert!(
        matches!(
            error,
            Error::Conflict {
                code: "invoice-not-open",
                ..
            }
        ),
        "{error}"
    );

    // The one minted on the stale read is never saved, so no one can pay it.
    assert_eq!(lightning.requests("make_invoice"), 1);
    let saved = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &open.id,
    )
    .await?;
    assert!(saved.is_none());

    Ok(())
}

// The payment dialog reads the invoice fresh, so once another method paid it, the
// unpaid Lightning invoice it showed before isn't shown again for the tenant to pay.
#[tokio::test]
async fn a_paid_invoice_gets_back_no_lightning_invoice_it_could_be_paid_by_again() -> Result<()> {
    let (core, _, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();
    billing::ensure_bolt11_for_invoice(&core, &open).await?;

    caravel_billing::tenants::commands::billing::mark_invoice_paid(
        core.db.pool(),
        &open.id,
        InvoiceMethod::Stripe,
        core.clock.now(),
    )
    .await?;
    let paid = billing::require_invoice(&core, &open.id).await?;
    let error = billing::ensure_bolt11_for_invoice(&core, &paid)
        .await
        .expect_err("a paid invoice's unpaid Lightning invoice isn't handed out");
    assert!(
        matches!(
            error,
            Error::Conflict {
                code: "invoice-not-open",
                ..
            }
        ),
        "{error}"
    );

    Ok(())
}

// A pass reads the open invoices before asking Stripe for the tenant's card, so a
// slow answer can leave it holding an invoice paid meanwhile, and the tenant's
// wallet mustn't then pay the Lightning invoice the payment dialog showed for it.
#[tokio::test]
async fn a_pass_holding_an_invoice_paid_meanwhile_doesnt_pay_its_lightning_invoice() -> Result<()> {
    let (core, lightning, stripe) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();
    let shown = billing::ensure_bolt11_for_invoice(&core, &open).await?;
    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Honest)).await?;

    let pass = get_tenant(&core, &tenant).await?;
    let (arrived, release) = stripe.hold_next_card_listing();
    let stale = billing::reconcile_subscription(&core, &pass, Collection::Charge);
    let paid_by_card = async {
        arrived.await.expect("the stale pass asks for the card");
        caravel_billing::tenants::commands::billing::mark_invoice_paid(
            core.db.pool(),
            &open.id,
            InvoiceMethod::Stripe,
            core.clock.now(),
        )
        .await?;
        release.send(()).expect("the stale pass awaits the card");
        Ok(())
    };
    futures_util::future::try_join(stale, paid_by_card).await?;

    assert_eq!(lightning.requests("pay_invoice"), 0);
    assert!(!lightning.is_paid(&shown.lnbc));
    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );

    // Nor is it handed to any other caller still holding the invoice open.
    let error = billing::ensure_bolt11_for_invoice(&core, &open)
        .await
        .expect_err("a paid invoice's unpaid Lightning invoice isn't handed out");
    assert!(
        matches!(
            error,
            Error::Conflict {
                code: "invoice-not-open",
                ..
            }
        ),
        "{error}"
    );

    Ok(())
}

// The payment dialog and a billing pass can ask for a Lightning invoice at once, and
// only the latest one saved is ever looked up again, so both get the same one.
#[tokio::test]
async fn lightning_invoices_made_at_once_are_one() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();

    // Neither has saved its Lightning invoice when the other looks for one.
    lightning.hold_invoices(2);
    let (first, second) = futures_util::future::try_join(
        billing::ensure_bolt11_for_invoice(&core, &open),
        billing::ensure_bolt11_for_invoice(&core, &open),
    )
    .await?;
    assert_eq!(lightning.requests("make_invoice"), 2);
    assert_eq!(first.id, second.id);
    let saved = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &open.id,
    )
    .await?;
    assert_eq!(saved.map(|bolt11| bolt11.id), Some(first.id));

    Ok(())
}

// A Checkout page opened on an invoice paid meanwhile is expired on Stripe before
// anyone sees it, so the tenant can't pay twice.
#[tokio::test]
async fn a_checkout_isnt_opened_for_an_invoice_paid_meanwhile() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let open = invoices(&core, &tenant).await?[0].clone();

    caravel_billing::tenants::commands::billing::mark_invoice_paid(
        core.db.pool(),
        &open.id,
        InvoiceMethod::Oob,
        core.clock.now(),
    )
    .await?;
    let error = billing::ensure_checkout_for_invoice(
        &core,
        &get_tenant(&core, &tenant).await?,
        &open,
        "http://app.relay.test/account",
    )
    .await
    .expect_err("a paid invoice gets no new Checkout session");
    assert!(
        matches!(
            error,
            Error::Conflict {
                code: "invoice-not-open",
                ..
            }
        ),
        "{error}"
    );

    assert_eq!(stripe.last_session().status, "expired");
    let saved = caravel_billing::tenants::queries::billing::get_checkout_for_invoice(
        core.db.pool(),
        &open.id,
    )
    .await?;
    assert!(saved.is_none());

    Ok(())
}

// Stripe replays the first answer given for an idempotency key, declines included,
// so each charge after a decline is a new attempt.
#[tokio::test]
async fn a_declined_card_is_charged_afresh_on_the_next_pass() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;

    stripe.set_decline_charges(true);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    assert!(invoices(&core, &tenant).await?[0].paid_at.is_none());
    assert!(get_tenant(&core, &tenant).await?.stripe_error.is_some());

    stripe.set_decline_charges(false);
    travel(&core, day(2026, 1, 7) + 3600);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );
    assert_eq!(get_tenant(&core, &tenant).await?.stripe_error, None);

    Ok(())
}

// A pass reads the open invoices before asking Stripe for the tenant's card, so a
// slow answer can leave it holding an invoice another pass charged meanwhile.
#[tokio::test]
async fn a_pass_holding_an_invoice_charged_meanwhile_doesnt_charge_it_again() -> Result<()> {
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.stripe = stripe.stripe();

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    reconcile(&core, &tenant).await?;
    let pass = get_tenant(&core, &tenant).await?;
    stripe.save_card(&pass.stripe_customer_id, "pm_1");

    let (arrived, release) = stripe.hold_next_card_listing();
    let stale = billing::reconcile_subscription(&core, &pass, Collection::Charge);
    let fresh = async {
        arrived.await.expect("the stale pass asks for the card");
        let fresh = billing::reconcile_subscription(&core, &pass, Collection::Charge).await;
        release.send(()).expect("the stale pass awaits the card");
        fresh
    };
    futures_util::future::try_join(stale, fresh).await?;

    assert_eq!(stripe.charges(), 1);
    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );

    Ok(())
}

// The platform's wallet, which issued the Lightning invoice, says whether it was
// paid: a tenant's wallet saying so isn't enough.
#[tokio::test]
async fn a_tenant_wallet_pays_only_when_the_platform_wallet_is_paid() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let (honest, liar) = (create_tenant(&core).await?, create_tenant(&core).await?);
    for (tenant, payer) in [(&honest, Payer::Honest), (&liar, Payer::Liar)] {
        hosting::set_tenant_nwc_url(&core, tenant, &lightning.wallet(payer)).await?;
        create_relay(&core, tenant, PLAN_BASIC).await?;
        reconcile(&core, tenant).await?;
    }

    for tenant in [&honest, &liar] {
        let pass = get_tenant(&core, tenant).await?;
        billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    }

    let honest_invoice = invoices(&core, &honest).await?[0].clone();
    let paid = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &honest_invoice.id,
    )
    .await?
    .expect("collecting made a Lightning invoice");
    assert!(lightning.is_paid(&paid.lnbc));
    assert_eq!(honest_invoice.method, Some(InvoiceMethod::Nwc));

    let liar_invoice = invoices(&core, &liar).await?[0].clone();
    let unpaid = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &liar_invoice.id,
    )
    .await?
    .expect("collecting made a Lightning invoice");
    assert!(!lightning.is_paid(&unpaid.lnbc));
    assert!(liar_invoice.paid_at.is_none());
    assert_eq!(
        get_tenant(&core, &liar).await?.nwc_error.as_deref(),
        Some("it said it paid, but no payment arrived")
    );

    Ok(())
}

// A wallet that refuses can't pay later, so the card is charged in the same pass.
#[tokio::test]
async fn a_wallet_that_refuses_leaves_the_card_to_pay_in_the_same_pass() -> Result<()> {
    let (core, lightning, stripe) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Broken)).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(lightning.requests("pay_invoice"), 1);
    assert_eq!(stripe.charges(), 1);
    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );
    assert!(get_tenant(&core, &tenant).await?.nwc_error.is_some());

    Ok(())
}

// A wallet whose answer is lost may have paid, so the card isn't charged, and a
// later pass records the payment once the platform's wallet shows it.
#[tokio::test]
async fn a_wallet_payment_whose_answer_is_lost_isnt_paid_again_by_card() -> Result<()> {
    let (core, lightning, stripe) = core_on_impatient_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Silent)).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(stripe.charges(), 0);
    let open = invoices(&core, &tenant).await?[0].clone();
    assert!(open.paid_at.is_none());

    let asked = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &open.id,
    )
    .await?
    .expect("collecting made a Lightning invoice");
    lightning.settle(&asked.lnbc);

    travel(&core, day(2026, 1, 7) + 600);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(stripe.charges(), 0);
    assert!(invoices(&core, &tenant).await?[0].paid_at.is_some());

    Ok(())
}

// A wallet that never answers may yet pay the Lightning invoice it was asked to, so
// the card waits until that expires unpaid, and is then charged before the wallet
// is asked again.
#[tokio::test]
async fn a_wallet_that_never_answers_holds_the_card_back_until_its_lightning_invoice_expires()
-> Result<()> {
    let (core, lightning, stripe) = core_on_impatient_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Silent)).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;

    // The Lightning invoice expires an hour after the first pass made it.
    for at in [0, 1800, 3600] {
        travel(&core, day(2026, 1, 7) + at);
        let pass = get_tenant(&core, &tenant).await?;
        billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
        assert_eq!(stripe.charges(), usize::from(at == 3600), "at {at}");
    }

    assert_eq!(lightning.requests("pay_invoice"), 1);
    let paid = invoices(&core, &tenant).await?[0].clone();
    assert_eq!(paid.method, Some(InvoiceMethod::Stripe));
    let asked = caravel_billing::tenants::queries::billing::get_bolt11_for_invoice(
        core.db.pool(),
        &paid.id,
    )
    .await?
    .expect("collecting made a Lightning invoice");
    assert!(!lightning.is_paid(&asked.lnbc));

    Ok(())
}

// A card charge whose answer is lost may have gone through, so the next pass
// replays it before the wallet is asked, and the replay's answer pays the invoice.
#[tokio::test]
async fn a_card_charge_of_unknown_outcome_is_replayed_before_the_wallet_is_asked() -> Result<()> {
    let (core, lightning, stripe) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    stripe.set_lose_charge_answers(true);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    assert!(invoices(&core, &tenant).await?[0].paid_at.is_none());

    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Honest)).await?;
    stripe.set_lose_charge_answers(false);
    travel(&core, day(2026, 1, 7) + 3600);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(stripe.charges(), 1);
    assert_eq!(lightning.requests("pay_invoice"), 0);
    assert_eq!(
        invoices(&core, &tenant).await?[0].method,
        Some(InvoiceMethod::Stripe)
    );

    Ok(())
}

// A replay whose answer is lost too leaves the charge as likely to have gone
// through as before, so the wallet isn't asked in that pass either.
#[tokio::test]
async fn a_replay_of_unknown_outcome_holds_the_wallet_back() -> Result<()> {
    let (core, lightning, stripe) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    stripe.set_lose_charge_answers(true);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Honest)).await?;
    travel(&core, day(2026, 1, 7) + 3600);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(lightning.requests("pay_invoice"), 0);
    let open = invoices(&core, &tenant).await?[0].clone();
    assert!(open.paid_at.is_none());
    assert!(
        caravel_billing::tenants::queries::billing::get_pending_intent_for_invoice(
            core.db.pool(),
            &open.id,
        )
        .await?
        .is_some()
    );

    Ok(())
}

// A replay Stripe refuses shows the charge never went through, so the wallet is
// asked to pay in the same pass.
#[tokio::test]
async fn a_refused_replay_leaves_the_wallet_to_pay_in_the_same_pass() -> Result<()> {
    let (core, lightning, stripe) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    stripe.save_card(
        &get_tenant(&core, &tenant).await?.stripe_customer_id,
        "pm_1",
    );
    create_relay(&core, &tenant, PLAN_BASIC).await?;
    stripe.set_decline_charges(true);
    stripe.set_lose_charge_answers(true);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Honest)).await?;
    stripe.set_lose_charge_answers(false);
    travel(&core, day(2026, 1, 7) + 3600);
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(stripe.charges(), 1);
    let paid = invoices(&core, &tenant).await?[0].clone();
    assert_eq!(paid.method, Some(InvoiceMethod::Nwc));
    assert!(
        caravel_billing::tenants::queries::billing::get_pending_intent_for_invoice(
            core.db.pool(),
            &paid.id,
        )
        .await?
        .is_none()
    );

    Ok(())
}

// A wallet that can't pay leaves the first invoice open, and the relays created
// after it wait on the draft. Once a wallet that can pay is connected, one pass pays
// the open invoice, bills the draft and pays that too.
#[tokio::test]
async fn a_wallet_that_pays_the_open_invoice_pays_the_draft_in_the_same_pass() -> Result<()> {
    let (core, lightning, _) = core_on_lightning().await;

    travel(&core, day(2026, 1, 7));
    let tenant = create_tenant(&core).await?;
    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Broken)).await?;
    for hour in 0..3 {
        travel(&core, day(2026, 1, 7) + hour * 3600);
        create_relay(&core, &tenant, PLAN_BASIC).await?;
        let pass = get_tenant(&core, &tenant).await?;
        billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;
    }

    // The later two each have 30 days and some hours of 31 left, which round to all
    // 31: 500 + 500.
    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500]);
    assert!(invoices(&core, &tenant).await?[0].paid_at.is_none());
    assert_eq!(outstanding(&core, &tenant).await?, 1000);

    hosting::set_tenant_nwc_url(&core, &tenant, &lightning.wallet(Payer::Honest)).await?;
    let pass = get_tenant(&core, &tenant).await?;
    billing::reconcile_subscription(&core, &pass, Collection::Charge).await?;

    assert_eq!(invoice_amounts(&core, &tenant).await?, vec![500, 1000]);
    for invoice in invoices(&core, &tenant).await? {
        assert_eq!(invoice.method, Some(InvoiceMethod::Nwc));
    }
    assert_eq!(outstanding(&core, &tenant).await?, 0);

    Ok(())
}

/// A core whose platform wallet is on a fake Lightning network, with a fake
/// Bitcoin price and a fake Stripe, so collecting reaches none of them.
async fn core_on_lightning() -> (Core, FakeLightning, FakeStripe) {
    let lightning = FakeLightning::start().await;
    let bitcoin = FakeBitcoin::start(100_000.0).await;
    let stripe = FakeStripe::start().await;
    let mut core = core().await;
    core.bitcoin = bitcoin.bitcoin();
    core.stripe = stripe.stripe();
    core.wallet = Wallet::allowing_private(&lightning.wallet(Payer::Honest))
        .expect("a fake wallet's url parses");
    (core, lightning, stripe)
}

/// A core on a fake Lightning network whose wallets are given up on after two
/// seconds, so a wallet that never answers doesn't hold a test up for a minute.
async fn core_on_impatient_lightning() -> (Core, FakeLightning, FakeStripe) {
    let (mut core, lightning, stripe) = core_on_lightning().await;
    core.wallet = core.wallet.with_timeout(Duration::from_secs(2));
    (core, lightning, stripe)
}

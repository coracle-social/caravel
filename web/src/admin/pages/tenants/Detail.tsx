import { useParams } from "@solidjs/router"
import { createMemo, createResource, createSignal, Show } from "solid-js"
import ActionsMenu, { ActionsMenuItem } from "@/shared/components/ActionsMenu"
import Avatar from "@/shared/components/Avatar"
import BackLink from "@/shared/components/BackLink"
import ConfirmDialog from "@/shared/components/ConfirmDialog"
import CopyNpub from "@/shared/components/CopyNpub"
import ResourceState from "@/shared/components/ResourceState"
import StatusBadge from "@/shared/components/StatusBadge"
import {
  banTenant,
  collectTenant,
  deleteTenant,
  getDraftInvoice,
  getTenant,
  listPayableInvoices,
  listRelayActivity,
  listRelayEvents,
  listTenantInvoices,
  listTenantRelays,
  relayName,
  revokeSessions,
  tenantStatus,
  unbanTenant,
} from "@/shared/lib/api"
import { formatError, formatLongDate, formatUsd } from "@/shared/lib/format"
import { profileName, useProfileMetadata } from "@/shared/lib/profiles"
import { shortenNpub } from "@/shared/lib/pubkey"
import { loaded } from "@/shared/lib/resource"
import { plans, setToastMessage } from "@/shared/lib/state"
import useMinLoading from "@/shared/lib/useMinLoading"
import Table from "@/admin/components/invoices/Table"
import Page from "@/admin/components/Page"
import Facts from "@/admin/components/tenants/Facts"
import Failing from "@/admin/components/tenants/Failing"
import History from "@/admin/components/tenants/History"
import Recent from "@/admin/components/tenants/Recent"
import Relays from "@/admin/components/tenants/Relays"
import { confirmation, type TenantAction } from "@/admin/lib/actions"
import { tenantHistory } from "@/admin/lib/history"
import { eventTotal } from "@/admin/lib/relays"
import { range, refreshAll, stats } from "@/admin/lib/state"
import { paymentFailing } from "@/admin/lib/tenants"
import { DAY, shortPeriod } from "@/admin/lib/time"

// How many recent events the page shows from each relay, and in all.
const EVENTS_PER_RELAY = 5
const EVENTS_SHOWN = 5

// Days an invoice may stay open before the tenant's relays are paused.
const GRACE_DAYS = 7

// Cents a draft can come to and still carry forward rather than be billed.
const CARRY_LIMIT = 100

export default function Detail() {
  const params = useParams()
  const pubkey = () => params.id ?? ""
  const [tenant, { refetch: refetchTenant }] = createResource(pubkey, getTenant)
  const [relays, { refetch: refetchRelays }] = createResource(pubkey, listTenantRelays)
  const [invoices, { refetch: refetchInvoices }] = createResource(pubkey, listTenantInvoices)
  const [draft, { refetch: refetchDraft }] = createResource(pubkey, getDraftInvoice)
  const metadata = useProfileMetadata(pubkey)
  const loading = useMinLoading(() => tenant.loading && !tenant())

  const relayIds = () => (loaded(relays) ?? []).map(relay => relay.id)
  const [activity] = createResource(relayIds, async ids => (await Promise.all(ids.map(id => listRelayActivity(id).then(result => result.activity)))).flat())
  const liveRelays = () => (loaded(relays) ?? []).filter(relay => relay.purged_at == null)
  const [events] = createResource(liveRelays, async live => {
    const pages = await Promise.all(
      live.map(relay =>
        listRelayEvents(relay.id, { exclude_own: true, limit: EVENTS_PER_RELAY })
          .then(found => found.map(event => ({ relayId: relay.id, relayName: relayName(relay), event })))
          .catch(() => []),
      ),
    )
    return pages.flat().sort((a, b) => b.event.created_at - a.event.created_at).slice(0, EVENTS_SHOWN)
  })

  const statsByRelay = createMemo(() => new Map((loaded(stats) ?? []).map(entry => [entry.relay_id, entry])))
  const payable = () => listPayableInvoices(loaded(invoices) ?? [])
  const owed = () => payable().reduce((total, invoice) => total + invoice.amount, 0)
  const paid = () => (loaded(invoices) ?? []).filter(invoice => invoice.paid_at != null).reduce((total, invoice) => total + invoice.amount, 0)
  const unbilled = () => loaded(draft)?.amount ?? 0
  const draftNote = () => {
    const amount = unbilled()
    if (amount < 0) return `, and a ${formatUsd(-amount)} credit comes off their next invoice`
    if (amount > CARRY_LIMIT) return `, and ${formatUsd(amount)} more is waiting to be billed`
    if (amount > 0) return `, and ${formatUsd(amount)} more carries forward to their next invoice`
    return ""
  }
  const label = () => profileName(metadata()) || shortenNpub(pubkey())
  const history = createMemo(() => {
    const t = loaded(tenant)
    return t ? tenantHistory(t, loaded(relays) ?? [], loaded(activity) ?? [], loaded(invoices) ?? [], plans()) : []
  })
  const recentSummary = () => {
    const live = liveRelays()
    const total = live.reduce((sum, relay) => sum + eventTotal(statsByRelay().get(relay.id)), 0)
    if (live.length === 0) return "They have no live relays."
    return `${total.toLocaleString()} events in the last ${range().label} on ${live.length === 1 ? relayName(live[0]) : `${live.length} relays`}.`
  }

  const [pending, setPending] = createSignal<TenantAction>()
  const [busy, setBusy] = createSignal(false)

  // A charge that fails leaves its invoice open and its reason on the tenant, for the banner.
  async function charge() {
    await collectTenant(pubkey())
    const open = listPayableInvoices(await listTenantInvoices(pubkey())).length
    if (open) setToastMessage(`Couldn't charge: ${open} ${open === 1 ? "invoice is" : "invoices are"} still open`)
    else setToastMessage("Charged", "success")
  }

  const run: Record<TenantAction, () => Promise<unknown>> = {
    charge,
    revoke: async () => {
      const { revoked } = await revokeSessions(pubkey())
      setToastMessage(`Ended ${revoked} ${revoked === 1 ? "session" : "sessions"}`, "success")
    },
    delete: async () => {
      await deleteTenant(pubkey())
      setToastMessage("Tenant deleted", "success")
    },
    ban: async () => {
      await banTenant(pubkey())
      setToastMessage("Tenant banned", "success")
    },
    unban: async () => {
      await unbanTenant(pubkey())
      setToastMessage("Tenant unbanned", "success")
    },
  }

  async function confirmAction() {
    const action = pending()
    if (!action || busy()) return
    setBusy(true)
    try {
      await run[action]()
      setPending(undefined)
    } catch (e) {
      setToastMessage(formatError(e, `Failed to ${action === "revoke" ? "revoke sessions" : `${action} tenant`}`))
    } finally {
      await Promise.allSettled([refetchTenant(), refetchRelays(), refetchInvoices(), refetchDraft()])
      void refreshAll()
      setBusy(false)
    }
  }

  const banner = () => {
    const t = loaded(tenant)
    if (!t || t.banned_at != null || (!paymentFailing(t) && t.churned_at == null)) return undefined
    const oldest = payable()[0]
    const source = t.stripe_error ? `Stripe said: “${t.stripe_error}”` : t.nwc_error ? `Their wallet couldn't be charged: “${t.nwc_error}”` : ""
    const owing = oldest
      ? `${formatUsd(owed())} is open on ${payable().length === 1 ? "the invoice" : `${payable().length} invoices, the oldest`} for ${shortPeriod(oldest.period_start, oldest.period_end)}${draftNote()}.`
      : ""
    const consequence =
      t.churned_at != null
        ? `Their relays have been paused for non-payment since ${formatLongDate(t.churned_at)}, until they pay.`
        : oldest
          ? `If it stays unpaid past ${formatLongDate(oldest.created_at + GRACE_DAYS * DAY)}, their relays will be paused.`
          : ""
    return { title: paymentFailing(t) ? "The last charge failed." : "This tenant is delinquent.", text: [source, owing, consequence].filter(Boolean).join(" ") }
  }

  const button = "rounded-lg border border-zinc-300 bg-white px-3.5 py-2 text-sm font-medium text-zinc-800 hover:bg-zinc-50 disabled:opacity-50"

  return (
    <Page
      before={<BackLink label="Back" />}
      title={
        <span class="flex flex-wrap items-center gap-3">
          <Avatar profile={metadata()} pubkey={pubkey()} class="h-12 w-12 shrink-0" fallbackClass="bg-zinc-200 text-base text-zinc-600" />
          <span class="min-w-0 truncate">{label()}</span>
          <Show when={loaded(tenant)}>
            {t => (
              <span class="flex gap-1.5">
                <StatusBadge status={tenantStatus(t())} />
                <Show when={paymentFailing(t()) && t().banned_at == null}>
                  <Failing />
                </Show>
              </span>
            )}
          </Show>
        </span>
      }
      subtitle={
        <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <CopyNpub pubkey={pubkey()} class="font-mono text-xs text-zinc-600" />
          <Show when={metadata()?.about}>{about => <span class="line-clamp-1 text-zinc-600">{about()}</span>}</Show>
        </span>
      }
      actions={
        <Show when={loaded(tenant)}>
          {t => (
            <div class="flex items-center gap-2">
              <Show when={t().banned_at == null && payable().length > 0}>
                <button type="button" onClick={() => setPending("charge")} class="rounded-lg bg-zinc-900 px-3.5 py-2 text-sm font-medium text-white hover:bg-zinc-700">
                  Retry charge
                </button>
              </Show>
              <button type="button" onClick={() => setPending("revoke")} class={button}>
                Revoke sessions
              </button>
              <ActionsMenu label="More actions: delete or ban tenant">
                {close => (
                  <Show
                    when={t().banned_at == null}
                    fallback={
                      <ActionsMenuItem tone="primary" onClick={() => {
                        close()
                        setPending("unban")
                      }}>
                        Unban tenant
                      </ActionsMenuItem>
                    }
                  >
                    <ActionsMenuItem tone="danger" onClick={() => {
                        close()
                        setPending("delete")
                      }}>
                      Delete tenant
                    </ActionsMenuItem>
                    <ActionsMenuItem tone="danger" onClick={() => {
                        close()
                        setPending("ban")
                      }}>
                      Ban tenant
                    </ActionsMenuItem>
                  </Show>
                )}
              </ActionsMenu>
            </div>
          )}
        </Show>
      }
    >
      <ResourceState loading={loading()} error={tenant.error} loadingText="Loading tenant..." errorText="Failed to load tenant." />
      <Show when={loaded(tenant)}>
        {t => (
          <>
            <Show when={banner()}>
              {b => (
                <div role="status" class="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-900">
                  <b>{b().title}</b> {b().text}
                </div>
              )}
            </Show>
            <Facts tenant={t()} onPayoutsChecked={() => void refetchTenant()} />
            <div class="flex flex-wrap items-start gap-5">
              <div class="flex min-w-0 flex-[2_1_560px] flex-col gap-5">
                <Relays relays={loaded(relays) ?? []} stats={statsByRelay()} plans={plans()} rangeLabel={range().label} />
                <section aria-labelledby="tenant-invoices" class="rounded-[14px] border border-zinc-200 bg-white p-5">
                  <div class="flex flex-wrap items-baseline gap-2.5">
                    <h2 id="tenant-invoices" class="text-[17px] font-semibold">
                      Invoices
                    </h2>
                    <span class="text-[13px] text-zinc-600">
                      {formatUsd(paid())} paid in all{owed() > 0 ? `, ${formatUsd(owed())} open${draftNote()}` : ""}
                    </span>
                  </div>
                  <div class="mt-2">
                    <Table invoices={loaded(invoices) ?? []} empty={invoices.loading ? "Loading…" : "No invoices yet."} />
                  </div>
                </section>
              </div>
              <aside class="flex min-w-0 flex-[1_1_300px] flex-col gap-5">
                <History entries={history()} loading={activity.loading || invoices.loading} />
                <Recent events={loaded(events) ?? []} summary={recentSummary()} loading={events.loading} />
              </aside>
            </div>
          </>
        )}
      </Show>
      <ConfirmDialog
        confirmation={pending() && confirmation(pending()!, label(), owed(), payable().length)}
        busy={busy()}
        onConfirm={confirmAction}
        onClose={() => {
          if (!busy()) setPending(undefined)
        }}
      />
    </Page>
  )
}

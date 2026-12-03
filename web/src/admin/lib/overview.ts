import { invoiceStatus, relayName, type Invoice, type Plan, type Relay, type Tenant } from "@/shared/lib/api"
import { formatPrice, formatUsd } from "@/shared/lib/format"
import { autopayConfigured } from "@/shared/lib/paymentMethod"
import { memberLimit, planName, type RelayRow } from "@/admin/lib/relays"
import { daysAgo, formatDays, monthStart } from "@/admin/lib/time"

export type AttentionLevel = "critical" | "serious" | "warning" | "info"

// Something an admin should look at, about a tenant or one of their relays.
export type Attention = {
  level: AttentionLevel
  kind: string
  subject: { type: "tenant"; pubkey: string } | { type: "relay"; relay: Relay }
  detail: string
  at: number | undefined
  href: string
}

const LEVEL_ORDER: AttentionLevel[] = ["critical", "serious", "warning", "info"]

// The open invoices a tenant owes on, oldest first.
const owedInvoices = (invoices: Invoice[]) =>
  invoices.filter(invoice => invoiceStatus(invoice) === "open" && invoice.amount > 0).sort((a, b) => a.created_at - b.created_at)

const sum = (invoices: Invoice[]) => invoices.reduce((total, invoice) => total + invoice.amount, 0)

// What needs an admin, most serious first and newest first within a level: failing
// payments, delinquent tenants, unpaid invoices, relays charging members whose tenant
// can't take payouts, relays at their member limit, and unverified custom domains.
export function attention(tenants: Tenant[], rows: RelayRow[], invoices: Invoice[], plans: Plan[]): Attention[] {
  const items: Attention[] = []
  const owed = new Map<string, Invoice[]>()
  for (const invoice of owedInvoices(invoices)) {
    owed.set(invoice.tenant_pubkey, [...(owed.get(invoice.tenant_pubkey) ?? []), invoice])
  }
  const live = tenants.filter(tenant => tenant.banned_at == null)
  const failing = new Set<string>()

  for (const tenant of live) {
    const tenantOwes = owed.get(tenant.pubkey) ?? []
    const error = tenant.stripe_error ? `Card: ${tenant.stripe_error}` : tenant.nwc_error ? `Lightning wallet: ${tenant.nwc_error}` : undefined
    if (error) {
      failing.add(tenant.pubkey)
      items.push({
        level: "critical",
        kind: "Payment failed",
        subject: { type: "tenant", pubkey: tenant.pubkey },
        detail: tenantOwes.length ? `${error} · ${formatUsd(sum(tenantOwes))} owed` : error,
        at: tenantOwes[0]?.created_at,
        href: `/tenants/${tenant.pubkey}`,
      })
    }
    if (tenant.churned_at != null) {
      const paused = rows.filter(row => row.relay.tenant_pubkey === tenant.pubkey && row.segment === "delinquent").length
      items.push({
        level: "serious",
        kind: "Delinquent",
        subject: { type: "tenant", pubkey: tenant.pubkey },
        detail: `${paused} ${paused === 1 ? "relay" : "relays"} paused for non-payment`,
        at: tenant.churned_at,
        href: `/tenants/${tenant.pubkey}`,
      })
    }
  }

  const tenantsByPubkey = new Map(tenants.map(tenant => [tenant.pubkey, tenant]))
  for (const [pubkey, tenantOwes] of owed) {
    const tenant = tenantsByPubkey.get(pubkey)
    if (!tenant || tenant.banned_at != null || failing.has(pubkey)) continue
    items.push({
      level: "warning",
      kind: "Invoice unpaid",
      subject: { type: "tenant", pubkey },
      detail: `${formatUsd(sum(tenantOwes))} open for ${formatDays(daysAgo(tenantOwes[0].created_at))}${autopayConfigured(tenant) ? "" : ", no payment method"}`,
      at: tenantOwes[0].created_at,
      href: `/tenants/${pubkey}`,
    })
  }

  for (const row of rows) {
    const relay = row.relay
    if (row.segment === "deleted") continue
    const tenant = tenantsByPubkey.get(relay.tenant_pubkey)
    if (relay.member_price > 0 && tenant && !tenant.payouts_ready) {
      items.push({
        level: "warning",
        kind: "Payouts not ready",
        subject: { type: "relay", relay },
        detail: `Charges members ${formatPrice(relay.member_price, relay.member_interval)}; Stripe hadn't approved payouts at the last check`,
        at: undefined,
        href: `/tenants/${relay.tenant_pubkey}`,
      })
    }
    const limit = memberLimit(relay, plans)
    if (limit !== null && row.stats && row.stats.members >= limit) {
      items.push({
        level: "info",
        kind: "At member limit",
        subject: { type: "relay", relay },
        detail: `${planName(relay.plan_id, plans)} plan, ${row.stats.members} of ${limit} members`,
        at: undefined,
        href: `/relays/${relay.id}`,
      })
    }
    if (relay.custom_domain && !relay.custom_domain_verified) {
      items.push({
        level: "info",
        kind: "Domain unverified",
        subject: { type: "relay", relay },
        detail: `${relay.custom_domain} doesn't point at ${relayName(relay)} yet`,
        at: undefined,
        href: `/relays/${relay.id}`,
      })
    }
  }

  return items.sort(
    (a, b) => LEVEL_ORDER.indexOf(a.level) - LEVEL_ORDER.indexOf(b.level) || (b.at ?? 0) - (a.at ?? 0),
  )
}

// What is owed on open invoices, how many, and when the oldest was cut.
export function openBalance(invoices: Invoice[]) {
  const open = owedInvoices(invoices)
  return { amount: sum(open), count: open.length, oldest: open[0]?.created_at }
}

// How many invoices cut since `since` stand paid, open and void.
export function invoiceCounts(invoices: Invoice[], since: number) {
  const counts = { paid: 0, open: 0, void: 0 }
  for (const invoice of invoices) {
    if (invoice.created_at >= since) counts[invoiceStatus(invoice)] += 1
  }
  return counts
}

// What the paid relays' plans bring in each month.
export const monthlyRecurring = (rows: RelayRow[], plans: Plan[]) =>
  rows
    .filter(row => row.segment === "paid")
    .reduce((total, row) => total + (plans.find(plan => plan.id === row.relay.plan_id)?.amount ?? 0), 0)

// What invoices collected in each of the last `months` calendar months, oldest first.
export function collectedByMonth(invoices: Invoice[], months: number) {
  const starts = Array.from({ length: months + 1 }, (_, i) => monthStart(i - months + 1))
  return starts.slice(0, months).map((start, i) =>
    sum(invoices.filter(invoice => invoice.paid_at != null && invoice.paid_at >= start && invoice.paid_at < starts[i + 1])),
  )
}

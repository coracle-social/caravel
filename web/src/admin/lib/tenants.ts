import { invoiceStatus, tenantStatus, type Invoice, type Relay, type Tenant } from "@/shared/lib/api"
import { FREE } from "@/shared/lib/plans"

// A tenant with what the admin's list shows of their relays and invoices.
export type TenantRow = {
  tenant: Tenant
  liveRelays: number
  paidRelays: number
  owed: number
  failing: boolean
}

export const TENANT_FILTERS = [
  { value: "all", label: "All" },
  { value: "active", label: "Active" },
  { value: "failing", label: "Payment failing" },
  { value: "delinquent", label: "Delinquent" },
  { value: "banned", label: "Banned" },
] as const

export type TenantFilter = (typeof TENANT_FILTERS)[number]["value"]

export const TENANT_SORTS = [
  { value: "newest", label: "Newest" },
  { value: "relays", label: "Most relays" },
  { value: "owed", label: "Most owed" },
] as const

export type TenantSort = (typeof TENANT_SORTS)[number]["value"]

// Whether a tenant's last charge by card or wallet failed.
export const paymentFailing = (tenant: Tenant) => Boolean(tenant.stripe_error || tenant.nwc_error)

export function tenantRows(tenants: Tenant[], relays: Relay[], invoices: Invoice[]): TenantRow[] {
  const relaysByTenant = new Map<string, Relay[]>()
  for (const relay of relays) {
    if (relay.purged_at == null) relaysByTenant.set(relay.tenant_pubkey, [...(relaysByTenant.get(relay.tenant_pubkey) ?? []), relay])
  }
  const owed = new Map<string, number>()
  for (const invoice of invoices) {
    if (invoiceStatus(invoice) === "open") owed.set(invoice.tenant_pubkey, (owed.get(invoice.tenant_pubkey) ?? 0) + invoice.amount)
  }
  return tenants.map(tenant => {
    const live = relaysByTenant.get(tenant.pubkey) ?? []
    return {
      tenant,
      liveRelays: live.length,
      paidRelays: live.filter(relay => relay.plan_id !== FREE && relay.status === "active").length,
      owed: owed.get(tenant.pubkey) ?? 0,
      failing: paymentFailing(tenant),
    }
  })
}

export function matchesFilter(row: TenantRow, filter: TenantFilter) {
  if (filter === "all") return true
  if (filter === "failing") return row.failing && row.tenant.banned_at == null
  return tenantStatus(row.tenant) === filter
}

const SORT_KEYS: Record<TenantSort, (row: TenantRow) => number> = {
  newest: row => row.tenant.created_at,
  relays: row => row.liveRelays,
  owed: row => row.owed,
}

export function sortTenantRows(rows: TenantRow[], sort: TenantSort) {
  const key = SORT_KEYS[sort]
  return [...rows].sort((a, b) => key(b) - key(a) || b.tenant.created_at - a.tenant.created_at)
}

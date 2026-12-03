import { canonicalHost, relayName, type Plan, type Relay, type RelayStats } from "@/shared/lib/api"
import { FREE } from "@/shared/lib/plans"
import { fuzzySearch } from "@/shared/lib/search"

// Where a relay stands: paid with an active subscription, free with or without
// events in the range, paused by its tenant, delinquent, or deleted.
export type Segment = "paid" | "free_active" | "free_quiet" | "paused" | "delinquent" | "deleted"

// A relay with how it was used over the range, as the admin's tables show it.
export type RelayRow = {
  relay: Relay
  stats: RelayStats | undefined
  segment: Segment
  events: number
}

export const SEGMENT_LABELS: Record<Segment, string> = {
  paid: "Paid",
  free_active: "Free, active",
  free_quiet: "Free, quiet",
  paused: "Paused",
  delinquent: "Delinquent",
  deleted: "Deleted",
}

// The overview's tabs and the relay list's filters, each a group of segments.
export const GROUPS = [
  { value: "all", label: "All live", segments: ["paid", "free_active", "free_quiet", "paused", "delinquent"] },
  { value: "paid", label: "Paid", segments: ["paid"] },
  { value: "free", label: "Free, active", segments: ["free_active"] },
  { value: "inactive", label: "Inactive", segments: ["free_quiet", "paused", "delinquent"] },
  { value: "deleted", label: "Deleted", segments: ["deleted"] },
] as const satisfies readonly { value: string; label: string; segments: readonly Segment[] }[]

export type Group = (typeof GROUPS)[number]["value"]

export const FEATURES = [
  { value: "custom_domain", label: "Custom domain", has: (relay: Relay) => Boolean(relay.custom_domain) },
  { value: "charges_members", label: "Charges members", has: (relay: Relay) => relay.member_price > 0 },
  { value: "blossom", label: "Blossom media", has: (relay: Relay) => relay.blossom_enabled === 1 },
  { value: "calls", label: "Calls", has: (relay: Relay) => relay.livekit_enabled === 1 },
] as const

export type Feature = (typeof FEATURES)[number]["value"]

export const SORTS = [
  { value: "events", label: "Most events" },
  { value: "members", label: "Most members" },
  { value: "storage", label: "Most storage" },
  { value: "newest", label: "Newest" },
  { value: "last_event", label: "Last event" },
] as const

export type Sort = (typeof SORTS)[number]["value"]

// What narrows the relay list: a group, a plan, a feature, and a search.
export type RelayFilter = {
  group: Group
  plan?: string
  feature?: Feature
  query: string
}

export const eventTotal = (stats: RelayStats | undefined) => stats?.events.reduce((sum, count) => sum + count, 0) ?? 0

export function relaySegment(relay: Relay, events: number): Segment {
  if (relay.purged_at != null) return "deleted"
  if (relay.status === "delinquent") return "delinquent"
  if (relay.status === "inactive") return "paused"
  if (relay.plan_id !== FREE) return "paid"
  return events > 0 ? "free_active" : "free_quiet"
}

export function relayRows(relays: Relay[], stats: RelayStats[]): RelayRow[] {
  const byRelay = new Map(stats.map(entry => [entry.relay_id, entry]))
  return relays.map(relay => {
    const relayStats = byRelay.get(relay.id)
    const events = eventTotal(relayStats)
    return { relay, stats: relayStats, segment: relaySegment(relay, events), events }
  })
}

export const inGroup = (row: RelayRow, group: Group) =>
  (GROUPS.find(candidate => candidate.value === group)?.segments as readonly Segment[] | undefined)?.includes(row.segment) ?? false

// The most members a relay's plan allows, or null when it has no limit.
export const memberLimit = (relay: Relay, plans: Plan[]) => plans.find(plan => plan.id === relay.plan_id)?.members ?? null

export const planName = (planId: string, plans: Plan[]) => plans.find(plan => plan.id === planId)?.name ?? planId

// The rows a filter keeps, matching the search against names, hosts and tenants' names.
export function filterRows(rows: RelayRow[], filter: RelayFilter, tenantName: (pubkey: string) => string | undefined) {
  const feature = FEATURES.find(candidate => candidate.value === filter.feature)
  const kept = rows.filter(
    row =>
      inGroup(row, filter.group) &&
      (!filter.plan || row.relay.plan_id === filter.plan) &&
      (!feature || feature.has(row.relay)),
  )
  const searchable = kept.map(row => ({
    row,
    name: relayName(row.relay),
    host: canonicalHost(row.relay),
    domain: row.relay.custom_domain,
    tenant: tenantName(row.relay.tenant_pubkey) ?? "",
    pubkey: row.relay.tenant_pubkey,
  }))
  return fuzzySearch(searchable, ["name", "host", "domain", "tenant", "pubkey"], filter.query.trim()).map(result => result.row)
}

const SORT_KEYS: Record<Sort, (row: RelayRow) => number> = {
  events: row => row.events,
  members: row => row.stats?.members ?? -1,
  storage: row => row.stats?.storage_bytes ?? -1,
  newest: row => row.relay.created_at,
  last_event: row => row.stats?.last_event_at ?? -1,
}

// The rows in descending order of `sort`, newest relay first among equals.
export function sortRows(rows: RelayRow[], sort: Sort) {
  const key = SORT_KEYS[sort]
  return [...rows].sort((a, b) => key(b) - key(a) || b.relay.created_at - a.relay.created_at)
}

// Each day's events summed over some rows, oldest first.
export function dailyEvents(rows: RelayRow[]) {
  const days = Math.max(0, ...rows.map(row => row.stats?.events.length ?? 0))
  return Array.from({ length: days }, (_, day) => rows.reduce((sum, row) => sum + (row.stats?.events[day] ?? 0), 0))
}

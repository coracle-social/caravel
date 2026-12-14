import { createResource, createSignal } from "solid-js"
import { account } from "@/shared/lib/account"
import { getRelayStats, listInvoices, listRelays, listTenants, listWhitelist, type ModerationItem } from "@/shared/lib/api"
import { loaded } from "@/shared/lib/resource"
import { identity } from "@/shared/lib/state"
import { DAY, now } from "@/admin/lib/time"

// The windows the dashboard counts recent events, uploads and invoices over.
export const RANGES = [
  { value: "7d", label: "7 days", days: 7 },
  { value: "30d", label: "30 days", days: 30 },
] as const

export type Range = (typeof RANGES)[number]

export const [range, setRange] = createSignal<Range>(RANGES[0])

// The signed-in admin, once the API has said they are one.
const admin = () => (identity()?.is_admin ? account()?.pubkey : undefined)

export const [tenants, { refetch: refetchTenants }] = createResource(admin, () => listTenants())
export const [relays, { refetch: refetchRelays }] = createResource(admin, () => listRelays())
export const [invoices, { refetch: refetchInvoices }] = createResource(admin, () => listInvoices())

// The ids of the relays whose items need no review.
export const [whitelist, { refetch: refetchWhitelist }] = createResource(admin, () => listWhitelist())

export const isWhitelisted = (relayId: string) => (loaded(whitelist) ?? []).includes(relayId)

// Whether an item waits for an admin's review: it is queued, and its relay is known not to be whitelisted.
export const isAwaitingReview = (item: ModerationItem) => item.is_queued && loaded(whitelist) !== undefined && !isWhitelisted(item.relay_id)

// Each live relay's figures over the chosen range, from the start of its first UTC day.
export const [stats, { refetch: refetchStats }] = createResource(
  () => (admin() ? range().days : undefined),
  days => getRelayStats(now() - (days - 1) * DAY),
)

// Read everything again, after an action that changes tenants, relays or invoices.
export function refreshAll() {
  return Promise.allSettled([refetchTenants(), refetchRelays(), refetchInvoices(), refetchStats()])
}

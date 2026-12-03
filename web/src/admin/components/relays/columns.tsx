import { Show } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import StatusBadge from "@/shared/components/StatusBadge"
import { canonicalHost, relayName, type Plan as PlanType } from "@/shared/lib/api"
import { formatBytes, formatPrice } from "@/shared/lib/format"
import Bars from "@/admin/components/Bars"
import Badge from "@/admin/components/relays/Badge"
import Plan from "@/admin/components/relays/Plan"
import type { Column } from "@/admin/components/relays/Table"
import Name from "@/admin/components/tenants/Name"
import { memberLimit, type Segment } from "@/admin/lib/relays"
import { shortAgo } from "@/admin/lib/time"

// The bars' color for a relay of each segment, matching the overview's breakdown.
export const SEGMENT_COLORS: Record<Segment, string> = {
  paid: "bg-blue-600",
  free_active: "bg-[#3b6fb8]",
  free_quiet: "bg-zinc-300",
  paused: "bg-zinc-400",
  delinquent: "bg-zinc-400",
  deleted: "bg-zinc-300",
}

export const relay = (plans: () => PlanType[]): Column => ({
  label: "Relay",
  width: "minmax(170px, 2fr)",
  cell: row => (
    <span class="flex min-w-0 items-center gap-2.5">
      <Badge relay={row.relay} />
      <span class="min-w-0">
        <span class="flex items-center gap-1.5">
          <span class="truncate text-sm font-medium">{relayName(row.relay)}</span>
          <Plan planId={row.relay.plan_id} plans={plans()} />
        </span>
        <span class="block truncate text-xs text-zinc-600">{row.relay.custom_domain || canonicalHost(row.relay)}</span>
      </span>
    </span>
  ),
})

export const tenant = (profiles: () => Record<string, ProfileContent | undefined>): Column => ({
  label: "Tenant",
  width: "minmax(100px, 1.2fr)",
  cell: row => <Name pubkey={row.relay.tenant_pubkey} profile={profiles()[row.relay.tenant_pubkey]} class="block truncate text-[13px] text-zinc-700" />,
})

const STATUS: Record<Segment, { status: string; label: string }> = {
  paid: { status: "active", label: "Active" },
  free_active: { status: "active", label: "Active" },
  free_quiet: { status: "inactive", label: "Quiet" },
  paused: { status: "inactive", label: "Paused" },
  delinquent: { status: "delinquent", label: "Delinquent" },
  deleted: { status: "deleted", label: "Deleted" },
}

export const status: Column = {
  label: "Status",
  width: "88px",
  cell: row => <StatusBadge status={STATUS[row.segment].status}>{STATUS[row.segment].label}</StatusBadge>,
}

export const members = (plans: () => PlanType[]): Column => ({
  label: "Members",
  width: "92px",
  cell: row => {
    const limit = () => memberLimit(row.relay, plans())
    const count = () => row.stats?.members
    const percent = () => Math.min(100, Math.round(((count() ?? 0) / (limit() ?? 1)) * 100))
    return (
      <Show when={count() !== undefined} fallback={<span class="text-[13px] text-zinc-500">—</span>}>
        <span class="flex flex-col gap-1">
          <span class="text-[13px] tabular-nums">{limit() === null ? count() : `${count()} / ${limit()}`}</span>
          <Show when={limit() !== null}>
            <span class="block h-1 overflow-hidden rounded-sm bg-zinc-100">
              <span class={`block h-1 rounded-sm ${percent() >= 100 ? "bg-orange-700" : "bg-zinc-500"}`} style={{ width: `${percent()}%` }} />
            </span>
          </Show>
        </span>
      </Show>
    )
  },
})

export const events = (label: string): Column => ({
  label,
  width: "minmax(112px, 1fr)",
  cell: row => (
    <span class="flex items-end gap-2">
      <Bars values={row.stats?.events ?? []} class={SEGMENT_COLORS[row.segment]} label={`${row.events} events`} />
      <span class="text-[13px] tabular-nums">{row.events.toLocaleString()}</span>
    </span>
  ),
})

export const storage: Column = {
  label: "Storage",
  width: "72px",
  align: "right",
  cell: row => (
    <span class={`whitespace-nowrap text-[13px] tabular-nums ${row.stats?.storage_bytes ? "" : "text-zinc-500"}`}>
      {row.stats?.storage_bytes ? formatBytes(row.stats.storage_bytes) : "—"}
    </span>
  ),
}

export const membership: Column = {
  label: "Membership",
  width: "104px",
  cell: row => (
    <span class={`whitespace-nowrap text-[13px] ${row.relay.member_price > 0 ? "" : "text-zinc-500"}`}>
      {row.relay.member_price > 0 ? formatPrice(row.relay.member_price, row.relay.member_interval) : "Free to join"}
    </span>
  ),
}

export const lastEvent: Column = {
  label: "Last event",
  width: "76px",
  align: "right",
  cell: row => (
    <span class="whitespace-nowrap text-[13px] text-zinc-600">{row.stats?.last_event_at ? shortAgo(row.stats.last_event_at) : "Never"}</span>
  ),
}

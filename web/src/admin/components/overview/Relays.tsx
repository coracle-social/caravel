import { A } from "@solidjs/router"
import { createMemo, createSignal } from "solid-js"
import type { Plan } from "@/shared/lib/api"
import Breakdown from "@/admin/components/Breakdown"
import Card from "@/admin/components/Card"
import { useProfiles } from "@/admin/components/Profiles"
import * as columns from "@/admin/components/relays/columns"
import Table from "@/admin/components/relays/Table"
import Tabs from "@/admin/components/Tabs"
import { inGroup, sortRows, type RelayRow, type Segment } from "@/admin/lib/relays"

// How many relays a tab shows.
const SHOWN = 6

const TABS = [
  { value: "paid", label: "Paid", noun: "paid relays", sort: "events" },
  { value: "free", label: "Free", noun: "active free relays", sort: "events" },
  { value: "inactive", label: "Inactive", noun: "inactive relays", sort: "last_event" },
] as const

type Tab = (typeof TABS)[number]

// The live relays: how they split between paid, free and inactive, and the busiest of each.
export default function Relays(props: { rows: RelayRow[]; plans: Plan[]; rangeLabel: string }) {
  const profiles = useProfiles()
  const [tab, setTab] = createSignal<Tab>(TABS[0])
  const live = createMemo(() => props.rows.filter(row => row.segment !== "deleted"))
  const count = (...segments: Segment[]) => live().filter(row => segments.includes(row.segment)).length
  const tabRows = createMemo(() => sortRows(live().filter(row => inGroup(row, tab().value)), tab().sort))
  const tableColumns = createMemo(() => [
    columns.relay(() => props.plans),
    columns.tenant(profiles),
    columns.members(() => props.plans),
    columns.events(`Events, ${props.rangeLabel}`),
    columns.storage,
    columns.lastEvent,
  ])

  return (
    <Card
      title="Relays"
      note={`${(count("paid") + count("free_active")).toLocaleString()} of ${live().length.toLocaleString()} active`}
      link={{ href: "/relays", label: "All relays" }}
      class="flex-[2_1_600px] pb-2"
    >
      <Breakdown
        parts={[
          { label: "Paid, subscription active", count: count("paid"), class: columns.SEGMENT_COLORS.paid },
          { label: "Free, active", count: count("free_active"), class: columns.SEGMENT_COLORS.free_active },
          { label: "Free, quiet", count: count("free_quiet"), class: columns.SEGMENT_COLORS.free_quiet },
          { label: "Paused or delinquent", count: count("paused", "delinquent"), class: columns.SEGMENT_COLORS.paused },
        ]}
      />
      <div class="mt-[18px]">
        <Tabs
          label="Which relays"
          tabs={TABS.map(option => ({ value: option.value, label: option.label, count: live().filter(row => inGroup(row, option.value)).length }))}
          selected={tab().value}
          onSelect={value => setTab(TABS.find(option => option.value === value)!)}
        />
      </div>
      <Table rows={tabRows().slice(0, SHOWN)} columns={tableColumns()} minWidth={670} empty={`No ${tab().noun}.`} />
      <p class="px-2 py-3 text-[13px] text-zinc-600">
        {tab().value === "inactive" ? "Most recently active first." : "The busiest first."}{" "}
        <A href={`/relays?group=${tab().value}&sort=${tab().sort}`} class="text-blue-800 hover:underline">
          View all {tabRows().length.toLocaleString()} {tab().noun} →
        </A>
      </p>
    </Card>
  )
}

import type { Invoice } from "@/shared/lib/api"
import { formatUsd } from "@/shared/lib/format"
import Card from "@/admin/components/Card"
import Table from "@/admin/components/invoices/Table"
import { useProfiles } from "@/admin/components/Profiles"
import { collectedByMonth, invoiceCounts } from "@/admin/lib/overview"

const SHOWN = 7

// How the range's invoices stand, and the latest few.
export default function Invoices(props: { invoices: Invoice[]; since: number; rangeLabel: string }) {
  const profiles = useProfiles()
  const counts = () => invoiceCounts(props.invoices, props.since)
  const collected = () => collectedByMonth(props.invoices, 1)[0]
  const month = new Date().toLocaleDateString(undefined, { month: "long" })

  const count = (label: string, value: number, colors: string) => (
    <div class={`rounded-[10px] px-3 py-2.5 ${colors}`}>
      <div class="text-xs font-semibold">{label}</div>
      <div class="mt-0.5 text-lg font-bold tabular-nums text-zinc-900">{value.toLocaleString()}</div>
    </div>
  )

  return (
    <Card title="Recent invoices" note={`${formatUsd(collected())} collected in ${month}`} link={{ href: "/invoices", label: "All invoices" }} class="flex-[1_1_460px]">
      <div class="mt-3.5 grid grid-cols-3 gap-2.5">
        {count("Paid", counts().paid, "bg-green-50 text-green-700")}
        {count("Open", counts().open, "bg-yellow-50 text-yellow-700")}
        {count("Void", counts().void, "bg-zinc-100 text-zinc-600")}
      </div>
      <p class="mt-1.5 text-xs text-zinc-500">Invoices cut in the last {props.rangeLabel}, as they stand now.</p>
      <div class="mt-2">
        <Table invoices={props.invoices.slice(0, SHOWN)} profiles={profiles()} empty="No invoices yet." />
      </div>
    </Card>
  )
}

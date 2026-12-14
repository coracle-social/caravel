import { createMemo, createResource } from "solid-js"
import { listActivity, listModeration } from "@/shared/lib/api"
import { formatUsd } from "@/shared/lib/format"
import { loaded } from "@/shared/lib/resource"
import { plans } from "@/shared/lib/state"
import ActivityList from "@/admin/components/activity/List"
import Card from "@/admin/components/Card"
import Attention from "@/admin/components/overview/Attention"
import Invoices from "@/admin/components/overview/Invoices"
import Moderation from "@/admin/components/overview/Moderation"
import Relays from "@/admin/components/overview/Relays"
import Page from "@/admin/components/Page"
import { useProfiles } from "@/admin/components/Profiles"
import Search from "@/admin/components/Search"
import Switch from "@/admin/components/Switch"
import Tile from "@/admin/components/Tile"
import { attention, collectedByMonth, monthlyRecurring, openBalance } from "@/admin/lib/overview"
import { dailyEvents, relayRows } from "@/admin/lib/relays"
import { invoices, range, RANGES, relays, setRange, stats, tenants } from "@/admin/lib/state"
import { DAY, daysAgo, formatDays, now } from "@/admin/lib/time"

// How many recent activities the overview shows.
const ACTIVITY_SHOWN = 8

// The admin's landing page: headline figures, the relays and what needs attention,
// then moderation, invoices and activity, each linking to its own page.
export default function Overview() {
  const profiles = useProfiles()
  const since = () => now() - range().days * DAY
  const [moderation] = createResource(() => listModeration({ status: "unmoderated" }))
  const [activity] = createResource(() => listActivity({ limit: ACTIVITY_SHOWN }))

  const rows = createMemo(() => relayRows(loaded(relays) ?? [], loaded(stats) ?? []))
  const relaysById = createMemo(() => new Map((loaded(relays) ?? []).map(relay => [relay.id, relay])))
  const count = (segment: string) => rows().filter(row => row.segment === segment).length
  const freeRows = () => rows().filter(row => row.segment === "free_active" || row.segment === "free_quiet")
  const balance = () => openBalance(loaded(invoices) ?? [])
  const recurring = () => monthlyRecurring(rows(), plans())
  const collected = () => collectedByMonth(loaded(invoices) ?? [], 6)
  const toModerate = () => {
    const page = loaded(moderation)
    if (!page) return { value: "—", note: moderation.loading ? "Loading…" : "Couldn't load the feed" }
    const events = page.items.filter(item => item.type === "event").length
    const uploads = page.items.length - events
    const plus = page.truncated ? "+" : ""
    return { value: `${page.items.length.toLocaleString()}${plus}`, note: `${events.toLocaleString()}${plus} events · ${uploads.toLocaleString()}${plus} uploads` }
  }
  const needs = createMemo(() => attention(loaded(tenants) ?? [], rows(), loaded(invoices) ?? [], plans()))

  return (
    <Page
      title="Overview"
      actions={
        <>
          <Search />
          <Switch label="Time range" options={RANGES} selected={range()} optionLabel={option => option.label} onSelect={setRange} />
        </>
      }
    >
      <section aria-label="Headline figures" class="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3.5">
        <Tile label="Paid relays" value={count("paid").toLocaleString()} note="with an active subscription" href="/relays?group=paid" />
        <Tile
          label="Free relays with events"
          value={count("free_active").toLocaleString()}
          note={`of ${freeRows().length.toLocaleString()} free relays, last ${range().label}`}
          spark={dailyEvents(freeRows())}
          sparkClass="text-[#3b6fb8]"
          href="/relays?group=free"
        />
        <Tile
          label="Monthly recurring"
          value={formatUsd(recurring()).replace(/\.00$/, "")}
          note={`${formatUsd(collected()[collected().length - 1] ?? 0)} collected this month`}
          spark={collected()}
          href="/invoices?status=paid"
        />
        <Tile
          label="Open invoices"
          value={formatUsd(balance().amount)}
          note={balance().count ? `${balance().count} ${balance().count === 1 ? "invoice" : "invoices"} · oldest ${formatDays(daysAgo(balance().oldest!))}` : "Nothing owed"}
          tone={balance().count ? "warning" : "neutral"}
          href="/invoices?status=open"
        />
        <Tile label="To moderate" value={toModerate().value} note={toModerate().note} href="/moderation" />
      </section>

      <div class="flex flex-wrap items-start gap-5">
        <Relays rows={rows()} plans={plans()} rangeLabel={range().label} />
        <Attention items={needs()} />
      </div>

      <div class="flex flex-wrap items-start gap-5">
        <Moderation page={loaded(moderation)} loading={moderation.loading} failed={Boolean(moderation.error)} relays={relaysById()} />
        <Invoices invoices={loaded(invoices) ?? []} since={since()} rangeLabel={range().label} />
      </div>

      <Card title="Recent activity" note="Relays created, changed, paused and deleted across the platform" link={{ href: "/activity", label: "Activity log" }}>
        <ActivityList activity={loaded(activity) ?? []} relays={relaysById()} plans={plans()} profiles={profiles()} empty={activity.loading ? "Loading…" : "No activity yet."} />
      </Card>
    </Page>
  )
}

import { useSearchParams } from "@solidjs/router"
import { createMemo, Show } from "solid-js"
import SearchInput from "@/shared/components/SearchInput"
import { profileName } from "@/shared/lib/profiles"
import { loaded } from "@/shared/lib/resource"
import { plans } from "@/shared/lib/state"
import Page from "@/admin/components/Page"
import Pager from "@/admin/components/Pager"
import Pills from "@/admin/components/Pills"
import { useProfiles } from "@/admin/components/Profiles"
import * as columns from "@/admin/components/relays/columns"
import Table from "@/admin/components/relays/Table"
import Select from "@/admin/components/Select"
import Switch from "@/admin/components/Switch"
import { FEATURES, filterRows, GROUPS, inGroup, relayRows, SORTS, sortRows, type Feature, type Group, type Sort } from "@/admin/lib/relays"
import { range, RANGES, relays, setRange, stats } from "@/admin/lib/state"

const PAGE_SIZE = 50

type Params = { group?: string; q?: string; plan?: string; feature?: string; sort?: string; page?: string }

// Every relay, narrowed by group, plan, feature and search, in the order picked.
// The filters live in the url, so the overview can link to a filtered list.
export default function List() {
  const profiles = useProfiles()
  const [params, setParams] = useSearchParams<Params>()
  const group = (): Group => GROUPS.find(option => option.value === params.group)?.value ?? "all"
  const sort = (): Sort => SORTS.find(option => option.value === params.sort)?.value ?? "events"
  const page = () => Math.max(0, Number(params.page) || 0)
  const feature = () => FEATURES.find(option => option.value === params.feature)?.value as Feature | undefined

  // A changed filter starts again from the first page; typing in the search replaces the history entry.
  const update = (changes: Params, replace = false) => setParams({ ...changes, page: undefined }, { replace })

  const rows = createMemo(() => relayRows(loaded(relays) ?? [], loaded(stats) ?? []))
  const filtered = createMemo(() =>
    sortRows(
      filterRows(rows(), { group: group(), plan: params.plan, feature: feature(), query: params.q ?? "" }, pubkey => profileName(profiles()[pubkey])),
      sort(),
    ),
  )
  const tableColumns = createMemo(() => [
    columns.relay(plans),
    columns.tenant(profiles),
    columns.status,
    columns.members(plans),
    columns.events(`Events, ${range().label}`),
    columns.storage,
    columns.membership,
    columns.lastEvent,
  ])

  return (
    <Page
      title="Relays"
      subtitle={`${rows().filter(row => row.segment !== "deleted").length.toLocaleString()} live, ${rows().filter(row => row.segment === "deleted").length.toLocaleString()} deleted`}
      actions={<Switch label="Time range" options={RANGES} selected={range()} optionLabel={option => option.label} onSelect={setRange} />}
    >
      <section class="rounded-[14px] border border-zinc-200 bg-white p-5 pb-3">
        <div class="flex flex-col gap-3.5">
          <Pills
            label="Which relays"
            options={GROUPS.map(option => ({ value: option.value, label: option.label, count: rows().filter(row => inGroup(row, option.value)).length }))}
            selected={group()}
            onSelect={value => update({ group: value === "all" ? undefined : value })}
          />
          <div class="flex flex-wrap items-center gap-3">
            <div class="min-w-[220px] flex-1">
              <SearchInput value={params.q ?? ""} onInput={value => update({ q: value || undefined }, true)} placeholder="Search by name, host or tenant..." />
            </div>
            <Select label="Plan" value={params.plan ?? ""} anyLabel="Any plan" options={plans().map(plan => ({ value: plan.id, label: plan.name }))} onChange={value => update({ plan: value || undefined })} />
            <Select label="Has" value={params.feature ?? ""} anyLabel="Anything" options={FEATURES} onChange={value => update({ feature: value || undefined })} />
            <Select label="Sort" value={sort()} options={SORTS} onChange={value => update({ sort: value === "events" ? undefined : value })} />
          </div>
        </div>
        <div class="mt-4">
          <Show when={!relays.loading || loaded(relays)} fallback={<p class="py-10 text-center text-sm text-zinc-500">Loading relays…</p>}>
            <Show when={!relays.error} fallback={<p class="py-10 text-center text-sm text-red-600">Couldn't load relays.</p>}>
              <Table rows={filtered().slice(page() * PAGE_SIZE, (page() + 1) * PAGE_SIZE)} columns={tableColumns()} minWidth={900} empty="No relays match." />
              <Pager page={page()} pageSize={PAGE_SIZE} total={filtered().length} onPage={next => setParams({ page: next ? String(next) : undefined })} />
            </Show>
          </Show>
        </div>
      </section>
    </Page>
  )
}

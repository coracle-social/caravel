import { A, useSearchParams } from "@solidjs/router"
import { createMemo, For, Show } from "solid-js"
import Avatar from "@/shared/components/Avatar"
import SearchInput from "@/shared/components/SearchInput"
import StatusBadge from "@/shared/components/StatusBadge"
import { tenantStatus } from "@/shared/lib/api"
import { formatDate, formatUsd } from "@/shared/lib/format"
import { profileName } from "@/shared/lib/profiles"
import { shortenNpub, toNpub } from "@/shared/lib/pubkey"
import { loaded } from "@/shared/lib/resource"
import { fuzzySearch } from "@/shared/lib/search"
import Page from "@/admin/components/Page"
import Pager from "@/admin/components/Pager"
import Pills from "@/admin/components/Pills"
import { useProfiles } from "@/admin/components/Profiles"
import Select from "@/admin/components/Select"
import Failing from "@/admin/components/tenants/Failing"
import Name from "@/admin/components/tenants/Name"
import { invoices, relays, tenants } from "@/admin/lib/state"
import { matchesFilter, sortTenantRows, TENANT_FILTERS, TENANT_SORTS, tenantRows, type TenantFilter, type TenantSort } from "@/admin/lib/tenants"

const PAGE_SIZE = 50

const GRID = { "grid-template-columns": "minmax(200px, 2fr) 190px 90px minmax(120px, 1fr) 90px 96px" }

type Params = { status?: string; q?: string; sort?: string; page?: string }

// Every tenant, narrowed by standing and search, with their relays, payment method and balance.
export default function List() {
  const profiles = useProfiles()
  const [params, setParams] = useSearchParams<Params>()
  const filter = (): TenantFilter => TENANT_FILTERS.find(option => option.value === params.status)?.value ?? "all"
  const sort = (): TenantSort => TENANT_SORTS.find(option => option.value === params.sort)?.value ?? "newest"
  const page = () => Math.max(0, Number(params.page) || 0)
  const update = (changes: Params, replace = false) => setParams({ ...changes, page: undefined }, { replace })

  const rows = createMemo(() => tenantRows(loaded(tenants) ?? [], loaded(relays) ?? [], loaded(invoices) ?? []))
  const filtered = createMemo(() => {
    const kept = rows().filter(row => matchesFilter(row, filter()))
    const searchable = kept.map(row => {
      const profile = profiles()[row.tenant.pubkey]
      return { row, pubkey: row.tenant.pubkey, npub: toNpub(row.tenant.pubkey), name: profileName(profile) ?? "", nip05: profile?.nip05 ?? "", about: profile?.about ?? "" }
    })
    const found = fuzzySearch(searchable, ["pubkey", "npub", "name", "nip05", "about"], (params.q ?? "").trim()).map(result => result.row)
    return sortTenantRows(found, sort())
  })

  return (
    <Page title="Tenants" subtitle={`${rows().length.toLocaleString()} tenants`}>
      <section class="rounded-[14px] border border-zinc-200 bg-white p-5 pb-3">
        <div class="flex flex-col gap-3.5">
          <Pills
            label="Which tenants"
            options={TENANT_FILTERS.map(option => ({ value: option.value, label: option.label, count: rows().filter(row => matchesFilter(row, option.value)).length }))}
            selected={filter()}
            onSelect={value => update({ status: value === "all" ? undefined : value })}
          />
          <div class="flex flex-wrap items-center gap-3">
            <div class="min-w-[220px] flex-1">
              <SearchInput value={params.q ?? ""} onInput={value => update({ q: value || undefined }, true)} placeholder="Search by name, npub or bio..." />
            </div>
            <Select label="Sort" value={sort()} options={TENANT_SORTS} onChange={value => update({ sort: value === "newest" ? undefined : value })} />
          </div>
        </div>
        <div class="mt-4 overflow-x-auto">
          <Show when={!tenants.loading || loaded(tenants)} fallback={<p class="py-10 text-center text-sm text-zinc-500">Loading tenants…</p>}>
            <Show when={!tenants.error} fallback={<p class="py-10 text-center text-sm text-red-600">Couldn't load tenants.</p>}>
              <div class="min-w-[800px]">
                <div class="grid gap-3 border-b border-zinc-100 px-2 py-2.5 text-xs font-medium text-zinc-600" style={GRID}>
                  <span>Tenant</span>
                  <span>Status</span>
                  <span>Relays</span>
                  <span>Pays with</span>
                  <span class="text-right">Owes</span>
                  <span class="text-right">Since</span>
                </div>
                <Show when={filtered().length > 0} fallback={<p class="px-2 py-8 text-center text-sm text-zinc-500">No tenants match.</p>}>
                  <For each={filtered().slice(page() * PAGE_SIZE, (page() + 1) * PAGE_SIZE)}>
                    {row => {
                      const profile = () => profiles()[row.tenant.pubkey]
                      return (
                        <A href={`/tenants/${row.tenant.pubkey}`} class="grid items-center gap-3 rounded-lg border-b border-zinc-100 px-2 py-2.5 text-[13px] text-zinc-900 hover:bg-zinc-50 hover:no-underline" style={GRID}>
                          <span class="flex min-w-0 items-center gap-2.5">
                            <Avatar profile={profile()} pubkey={row.tenant.pubkey} class="h-8 w-8 shrink-0" fallbackClass="bg-zinc-200 text-xs text-zinc-600" />
                            <span class="min-w-0">
                              <Name pubkey={row.tenant.pubkey} profile={profile()} class="block truncate text-sm font-medium" />
                              <Show when={profileName(profile())}>
                                <span class="block truncate font-mono text-xs text-zinc-500">{shortenNpub(row.tenant.pubkey)}</span>
                              </Show>
                            </span>
                          </span>
                          <span class="flex gap-1">
                            <StatusBadge status={tenantStatus(row.tenant)} />
                            <Show when={row.failing && row.tenant.banned_at == null}>
                              <Failing />
                            </Show>
                          </span>
                          <span class="tabular-nums">
                            {row.liveRelays}
                            <Show when={row.paidRelays > 0}>
                              <span class="text-zinc-500"> · {row.paidRelays} paid</span>
                            </Show>
                          </span>
                          <span class="truncate text-zinc-600">
                            {[row.tenant.stripe_payment_method_id && "Card", row.tenant.nwc_is_set && "Lightning"].filter(Boolean).join(", ") || "Nothing saved"}
                          </span>
                          <span class={`text-right tabular-nums ${row.owed > 0 ? "font-medium text-amber-700" : "text-zinc-500"}`}>{row.owed > 0 ? formatUsd(row.owed) : "—"}</span>
                          <span class="text-right text-zinc-600">{formatDate(row.tenant.created_at)}</span>
                        </A>
                      )
                    }}
                  </For>
                </Show>
              </div>
              <Pager page={page()} pageSize={PAGE_SIZE} total={filtered().length} onPage={next => setParams({ page: next ? String(next) : undefined })} />
            </Show>
          </Show>
        </div>
      </section>
    </Page>
  )
}

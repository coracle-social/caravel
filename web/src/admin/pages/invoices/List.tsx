import { useSearchParams } from "@solidjs/router"
import { createMemo, Show } from "solid-js"
import SearchInput from "@/shared/components/SearchInput"
import { invoiceStatus, type InvoiceStatus } from "@/shared/lib/api"
import { formatUsd } from "@/shared/lib/format"
import { profileName } from "@/shared/lib/profiles"
import { loaded } from "@/shared/lib/resource"
import { fuzzySearch } from "@/shared/lib/search"
import Table from "@/admin/components/invoices/Table"
import Page from "@/admin/components/Page"
import Pager from "@/admin/components/Pager"
import Pills from "@/admin/components/Pills"
import { useProfiles } from "@/admin/components/Profiles"
import { invoices } from "@/admin/lib/state"

const PAGE_SIZE = 50

const FILTERS = [
  { value: "all", label: "All" },
  { value: "open", label: "Open" },
  { value: "paid", label: "Paid" },
  { value: "void", label: "Void" },
] as const

type Filter = (typeof FILTERS)[number]["value"]

type Params = { status?: string; q?: string; page?: string }

// Every invoice, newest first, narrowed by status and by tenant or invoice id.
export default function List() {
  const profiles = useProfiles()
  const [params, setParams] = useSearchParams<Params>()
  const filter = (): Filter => FILTERS.find(option => option.value === params.status)?.value ?? "all"
  const page = () => Math.max(0, Number(params.page) || 0)
  const update = (changes: Params, replace = false) => setParams({ ...changes, page: undefined }, { replace })

  const all = () => loaded(invoices) ?? []
  const matches = (status: InvoiceStatus | "all") => all().filter(invoice => status === "all" || invoiceStatus(invoice) === status)
  const filtered = createMemo(() => {
    const searchable = matches(filter()).map(invoice => ({ invoice, id: invoice.id, pubkey: invoice.tenant_pubkey, tenant: profileName(profiles()[invoice.tenant_pubkey]) ?? "" }))
    return fuzzySearch(searchable, ["id", "pubkey", "tenant"], (params.q ?? "").trim()).map(result => result.invoice)
  })
  const total = () => filtered().reduce((sum, invoice) => sum + invoice.amount, 0)

  return (
    <Page title="Invoices" subtitle={`${filtered().length.toLocaleString()} invoices, ${formatUsd(total())}`}>
      <section class="rounded-[14px] border border-zinc-200 bg-white p-5 pb-3">
        <div class="flex flex-col gap-3.5">
          <Pills
            label="Which invoices"
            options={FILTERS.map(option => ({ value: option.value, label: option.label, count: matches(option.value).length }))}
            selected={filter()}
            onSelect={value => update({ status: value === "all" ? undefined : value })}
          />
          <SearchInput value={params.q ?? ""} onInput={value => update({ q: value || undefined }, true)} placeholder="Search by tenant or invoice id..." />
        </div>
        <div class="mt-4">
          <Show when={!invoices.loading || loaded(invoices)} fallback={<p class="py-10 text-center text-sm text-zinc-500">Loading invoices…</p>}>
            <Show when={!invoices.error} fallback={<p class="py-10 text-center text-sm text-red-600">Couldn't load invoices.</p>}>
              <Table invoices={filtered().slice(page() * PAGE_SIZE, (page() + 1) * PAGE_SIZE)} profiles={profiles()} empty="No invoices match." />
              <Pager page={page()} pageSize={PAGE_SIZE} total={filtered().length} onPage={next => setParams({ page: next ? String(next) : undefined })} />
            </Show>
          </Show>
        </div>
      </section>
    </Page>
  )
}

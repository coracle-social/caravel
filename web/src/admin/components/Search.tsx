import { A, useNavigate } from "@solidjs/router"
import { createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js"
import { canonicalHost, relayName, tenantStatus } from "@/shared/lib/api"
import { formatUsd } from "@/shared/lib/format"
import { profileName } from "@/shared/lib/profiles"
import { toNpub } from "@/shared/lib/pubkey"
import { loaded } from "@/shared/lib/resource"
import { fuzzySearch } from "@/shared/lib/search"
import Icon from "@/admin/components/Icon"
import { useProfiles } from "@/admin/components/Profiles"
import Name from "@/admin/components/tenants/Name"
import { invoices, relays, tenants } from "@/admin/lib/state"

// The most matches shown of each kind.
const LIMIT = 4

// A search across tenants, relays and invoices that jumps to the one picked. ⌘K focuses it.
export default function Search() {
  const navigate = useNavigate()
  const profiles = useProfiles()
  const [query, setQuery] = createSignal("")
  const [open, setOpen] = createSignal(false)
  let input: HTMLInputElement | undefined

  const results = createMemo(() => {
    const q = query().trim()
    if (!q) return []
    const tenantMatches = fuzzySearch(
      (loaded(tenants) ?? []).map(tenant => ({ tenant, pubkey: tenant.pubkey, npub: toNpub(tenant.pubkey), name: profileName(profiles()[tenant.pubkey]) ?? "" })),
      ["pubkey", "npub", "name"],
      q,
    )
      .slice(0, LIMIT)
      .map(match => ({ href: `/tenants/${match.tenant.pubkey}`, kind: "Tenant", pubkey: match.tenant.pubkey, label: undefined, note: tenantStatus(match.tenant) }))
    const relayMatches = fuzzySearch(
      (loaded(relays) ?? []).map(relay => ({ relay, name: relayName(relay), host: canonicalHost(relay), domain: relay.custom_domain, id: relay.id })),
      ["name", "host", "domain", "id"],
      q,
    )
      .slice(0, LIMIT)
      .map(match => ({ href: `/relays/${match.relay.id}`, kind: "Relay", pubkey: undefined, label: match.name, note: match.host }))
    const invoiceMatches = (loaded(invoices) ?? [])
      .filter(invoice => invoice.id.startsWith(q))
      .slice(0, LIMIT)
      .map(invoice => ({ href: `/invoices/${invoice.id}`, kind: "Invoice", pubkey: undefined, label: invoice.id, note: formatUsd(invoice.amount) }))
    return [...tenantMatches, ...relayMatches, ...invoiceMatches]
  })

  onMount(() => {
    const focus = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault()
        input?.focus()
      }
    }
    window.addEventListener("keydown", focus)
    onCleanup(() => window.removeEventListener("keydown", focus))
  })

  const close = () => {
    setOpen(false)
    setQuery("")
  }

  return (
    <div class="relative flex-[0_1_320px]" onFocusOut={event => !event.currentTarget.contains(event.relatedTarget as Node) && setOpen(false)}>
      <label class="sr-only" for="admin-search">
        Search tenants, relays and invoices
      </label>
      <span class="pointer-events-none absolute left-3 top-[11px] text-zinc-500">
        <Icon name="search" strokeWidth={2} />
      </span>
      <input
        ref={input}
        id="admin-search"
        type="search"
        autocomplete="off"
        placeholder="Search tenants, relays, invoices…"
        value={query()}
        onInput={event => {
          setQuery(event.currentTarget.value)
          setOpen(true)
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={event => {
          if (event.key === "Escape") close()
          if (event.key === "Enter" && results()[0]) {
            navigate(results()[0].href)
            close()
          }
        }}
        class="h-10 w-full rounded-[10px] border border-zinc-300 bg-white pl-[38px] pr-14 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
      />
      <span class="pointer-events-none absolute right-2.5 top-2.5 rounded-[5px] border border-zinc-300 px-1.5 text-xs text-zinc-600">⌘K</span>
      <Show when={open() && query().trim()}>
        <div class="absolute inset-x-0 top-11 z-30 max-h-96 overflow-y-auto rounded-xl border border-zinc-200 bg-white p-1.5 shadow-lg">
          <Show when={results().length > 0} fallback={<p class="px-3 py-4 text-sm text-zinc-500">Nothing matches.</p>}>
            <ul>
              <For each={results()}>
                {result => (
                  <li>
                    <A href={result.href} onClick={close} class="flex items-center gap-3 rounded-lg px-3 py-2 text-sm text-zinc-900 hover:bg-zinc-50 hover:no-underline">
                      <span class="w-14 shrink-0 text-xs font-medium text-zinc-500">{result.kind}</span>
                      <span class="min-w-0 flex-1 truncate font-medium">
                        <Show when={result.pubkey} fallback={result.label}>
                          {pubkey => <Name pubkey={pubkey()} profile={profiles()[pubkey()]} />}
                        </Show>
                      </span>
                      <span class="shrink-0 truncate text-xs text-zinc-500">{result.note}</span>
                    </A>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </div>
      </Show>
    </div>
  )
}

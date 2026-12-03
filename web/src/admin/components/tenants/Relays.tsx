import { A } from "@solidjs/router"
import { For, Show } from "solid-js"
import StatusBadge from "@/shared/components/StatusBadge"
import { canonicalHost, relayName, relayStatus, type Plan as PlanType, type Relay, type RelayStats } from "@/shared/lib/api"
import { formatBytes, formatDate } from "@/shared/lib/format"
import Badge from "@/admin/components/relays/Badge"
import Plan from "@/admin/components/relays/Plan"
import { eventTotal, memberLimit } from "@/admin/lib/relays"

// A tenant's relays: the live ones with how they're used, then the deleted ones in a line each.
export default function Relays(props: { relays: Relay[]; stats: Map<string, RelayStats>; plans: PlanType[]; rangeLabel: string }) {
  const live = () => props.relays.filter(relay => relay.purged_at == null)
  const deleted = () => props.relays.filter(relay => relay.purged_at != null)
  const summary = () => [live().length && `${live().length} live`, deleted().length && `${deleted().length} deleted`].filter(Boolean).join(", ")
  const storageLimit = (relay: Relay) => props.plans.find(plan => plan.id === relay.plan_id)?.storage_gb ?? 0

  return (
    <section aria-labelledby="tenant-relays" class="rounded-[14px] border border-zinc-200 bg-white p-5">
      <h2 id="tenant-relays" class="text-[17px] font-semibold">
        Relays <span class="text-[13px] font-normal text-zinc-600">{summary() ? `· ${summary()}` : ""}</span>
      </h2>
      <Show when={props.relays.length > 0} fallback={<p class="py-6 text-center text-sm text-zinc-500">No relays.</p>}>
        <ul class="mt-3 flex flex-col gap-1">
          <For each={live()}>
            {relay => {
              const stats = () => props.stats.get(relay.id)
              const limit = () => memberLimit(relay, props.plans)
              return (
                <li>
                  <A href={`/relays/${relay.id}`} class="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-lg px-2 py-2.5 text-zinc-900 hover:bg-zinc-50 hover:no-underline">
                    <span class="flex min-w-[220px] flex-1 items-center gap-2.5">
                      <Badge relay={relay} />
                      <span class="min-w-0">
                        <span class="flex items-center gap-1.5">
                          <span class="truncate text-sm font-medium">{relayName(relay)}</span>
                          <Plan planId={relay.plan_id} plans={props.plans} />
                          <StatusBadge status={relayStatus(relay)} />
                        </span>
                        <span class="block truncate text-xs text-zinc-600">
                          {relay.custom_domain || canonicalHost(relay)} · since {formatDate(relay.created_at)}
                        </span>
                      </span>
                    </span>
                    <span class="grid grid-cols-3 gap-x-5 text-right">
                      <span class="text-[11px] text-zinc-500">Members</span>
                      <span class="text-[11px] text-zinc-500">Events, {props.rangeLabel}</span>
                      <span class="text-[11px] text-zinc-500">Storage</span>
                      <span class="text-[13px] tabular-nums">{stats() ? (limit() === null ? stats()!.members : `${stats()!.members} / ${limit()}`) : "—"}</span>
                      <span class="text-[13px] tabular-nums">{eventTotal(stats()).toLocaleString()}</span>
                      <span class="text-[13px] tabular-nums">
                        {stats()?.storage_bytes ? formatBytes(stats()!.storage_bytes) : "None"}
                        {storageLimit(relay) ? ` of ${storageLimit(relay)} GB` : ""}
                      </span>
                    </span>
                  </A>
                </li>
              )
            }}
          </For>
          <For each={deleted()}>
            {relay => (
              <li class="px-2 py-1.5 text-[13px] text-zinc-600">
                <A href={`/relays/${relay.id}`} class="font-medium text-zinc-700 hover:underline">
                  {relayName(relay)}
                </A>{" "}
                {canonicalHost(relay)} · deleted {formatDate(relay.purged_at!)}
                {relay.erased_at != null ? ", data erased" : ""}
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  )
}

import { A } from "@solidjs/router"
import { createSignal, For, Show } from "solid-js"
import { countBy, sortBy } from "@welshman/lib"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { canonicalHost, relayName, type Relay } from "@/shared/lib/api"
import Toggle from "@/admin/components/whitelist/Toggle"
import type { Digest } from "@/admin/lib/digests"
import CopyNpub from "@/shared/components/CopyNpub"
import { profileName } from "@/shared/lib/profiles"
import { formatTimeAgo } from "@/shared/lib/format"
import { kindLabel } from "@/shared/lib/kinds"

// A digest as one card: how many events of each kind and from each relay, over what time, and the events themselves when expanded.
export default function Digest(props: {
  digest: Digest
  relays: Map<string, Relay>
  metadata: Record<string, ProfileContent | undefined>
  // Some event it covers waits for review, so it carries an Unmoderated badge.
  isUnmoderated?: boolean
}) {
  const [expanded, setExpanded] = createSignal(false)
  const count = () => props.digest.items.length
  const kindCounts = () => sortBy(([, kindCount]) => -kindCount, countBy(item => item.data.kind, props.digest.items))
  const relayCounts = () => sortBy(([, relayCount]) => -relayCount, countBy(item => item.relay_id, props.digest.items))
  const span = () => {
    const newest = formatTimeAgo(props.digest.items[0].seen_at)
    const oldest = formatTimeAgo(props.digest.items[count() - 1].seen_at)
    return newest === oldest ? newest : `${newest} – ${oldest}`
  }

  return (
    <article class="rounded-lg border border-gray-200 bg-white p-4">
      <div class="flex items-start justify-between gap-3">
        <p class="text-sm font-medium text-gray-900">
          {count().toLocaleString()} illegible {count() === 1 ? "event" : "events"}
        </p>
        <div class="flex shrink-0 items-center gap-2">
          <Show when={props.isUnmoderated}>
            <span class="inline-flex items-center rounded-full border border-amber-200 bg-amber-50 px-2.5 py-0.5 text-xs font-medium text-amber-800">
              Unmoderated
            </span>
          </Show>
          <span class="text-xs text-gray-500">{span()}</span>
        </div>
      </div>

      <div class="mt-3 flex flex-wrap gap-2">
        <For each={kindCounts()}>
          {([kind, kindCount]) => (
            <span class="inline-flex items-center rounded-full border border-gray-200 bg-gray-50 px-2.5 py-0.5 text-xs font-medium text-gray-700">
              {kindLabel(kind)} × {kindCount.toLocaleString()}
            </span>
          )}
        </For>
      </div>

      <ul class="mt-3 space-y-1.5">
        <For each={relayCounts()}>
          {([relayId, relayCount]) => (
            <li class="flex items-center justify-between gap-3">
              <A href={`/relays/${relayId}`} class="min-w-0 truncate text-xs text-gray-500 hover:text-gray-900 hover:underline">
                <Show when={props.relays.get(relayId)} fallback={relayId}>
                  {(relay) => <>{relayName(relay())} · {canonicalHost(relay())}</>}
                </Show>
              </A>
              <span class="flex shrink-0 items-center gap-3">
                <span class="text-xs text-gray-500">{relayCount.toLocaleString()}</span>
                <Toggle relayId={relayId} />
              </span>
            </li>
          )}
        </For>
      </ul>

      <div class="mt-3 border-t border-gray-100 pt-3">
        <button
          type="button"
          class="text-xs font-medium text-gray-700 hover:text-gray-900 hover:underline"
          aria-expanded={expanded()}
          onClick={() => setExpanded(!expanded())}
        >
          {expanded() ? "Hide events" : "Show events"}
        </button>
        <Show when={expanded()}>
          <ul class="mt-2 divide-y divide-gray-100">
            <For each={props.digest.items}>
              {item => (
                <li class="min-w-0 py-1.5 text-xs text-gray-500">
                  <div class="flex min-w-0 items-center gap-2">
                    <span class="shrink-0 font-medium text-gray-700">{kindLabel(item.data.kind)}</span>
                    <Show when={profileName(props.metadata[item.data.pubkey])} fallback={<CopyNpub pubkey={item.data.pubkey} />}>
                      {name => <span class="truncate text-gray-900">{name()}</span>}
                    </Show>
                    <span class="truncate">
                      <Show when={props.relays.get(item.relay_id)} fallback={item.relay_id}>
                        {(relay) => relayName(relay())}
                      </Show>
                    </span>
                    <span class="ml-auto shrink-0">{formatTimeAgo(item.seen_at)}</span>
                  </div>
                  <Show when={item.data.content.trim()}>
                    <p class="mt-0.5 truncate font-mono">{item.data.content}</p>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </article>
  )
}

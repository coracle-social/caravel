import { A } from "@solidjs/router"
import { For, Show } from "solid-js"
import { kindLabel } from "@/shared/lib/kinds"
import { useProfileMetadataMap } from "@/shared/lib/profiles"
import { uniq } from "@welshman/lib"
import type { NostrEvent } from "@/shared/lib/api"
import Name from "@/admin/components/tenants/Name"
import { shortAgo } from "@/admin/lib/time"

// An event, and which of the tenant's relays it is on.
export type RelayEvent = { relayId: string; relayName: string; event: NostrEvent }

// The latest events members published on a tenant's relays.
export default function Recent(props: { events: RelayEvent[]; summary: string; loading: boolean }) {
  const authors = useProfileMetadataMap(() => uniq(props.events.map(entry => entry.event.pubkey)))

  return (
    <section aria-labelledby="tenant-recent" class="rounded-[14px] border border-zinc-200 bg-white p-5">
      <div class="flex items-baseline gap-2">
        <h2 id="tenant-recent" class="text-[17px] font-semibold">
          On their relays
        </h2>
        <A href="/moderation" class="ml-auto text-[13px] font-medium text-blue-800 hover:underline">
          Moderation →
        </A>
      </div>
      <p class="mt-1 text-[13px] text-zinc-600">{props.summary}</p>
      <Show when={props.events.length > 0} fallback={<p class="py-6 text-center text-sm text-zinc-500">{props.loading ? "Loading…" : "No events yet."}</p>}>
        <ul class="mt-2 flex flex-col">
          <For each={props.events}>
            {entry => (
              <li class="border-t border-zinc-100 py-2.5 text-[13px]">
                <span class="flex items-center gap-2">
                  <Name pubkey={entry.event.pubkey} profile={authors()[entry.event.pubkey]} class="truncate font-semibold" />
                  <span class="shrink-0 rounded-full border border-zinc-200 bg-zinc-50 px-[7px] text-[11px] text-zinc-700">{kindLabel(entry.event.kind)}</span>
                  <span class="ml-auto whitespace-nowrap text-xs text-zinc-500">{shortAgo(entry.event.created_at)}</span>
                </span>
                <span class={`mt-1 line-clamp-2 block break-words ${entry.event.content.trim() ? "text-zinc-800" : "italic text-zinc-500"}`}>
                  {entry.event.kind === 0 ? "Updated their profile" : entry.event.content.trim() || "No content"}
                </span>
                <A href={`/moderation?relay=${entry.relayId}`} class="mt-0.5 inline-block text-xs text-zinc-600 hover:underline">
                  {entry.relayName}
                </A>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  )
}

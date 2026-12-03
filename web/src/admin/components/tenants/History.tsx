import { For, Show } from "solid-js"
import { formatDate } from "@/shared/lib/format"
import Dot from "@/admin/components/Dot"
import type { HistoryEntry } from "@/admin/lib/history"

// How many entries show before the rest are asked for.
const SHOWN = 12

// What happened on a tenant's account, newest first.
export default function History(props: { entries: HistoryEntry[]; loading: boolean }) {
  return (
    <section aria-labelledby="tenant-history" class="rounded-[14px] border border-zinc-200 bg-white p-5">
      <h2 id="tenant-history" class="text-[17px] font-semibold">
        History
      </h2>
      <Show when={props.entries.length > 0} fallback={<p class="py-6 text-center text-sm text-zinc-500">{props.loading ? "Loading…" : "Nothing yet."}</p>}>
        <ol class="mt-3 flex flex-col">
          <For each={props.entries.slice(0, SHOWN)}>
            {entry => (
              <li class="flex items-start gap-2.5 border-t border-zinc-100 py-2 first:border-t-0">
                <Dot tone={entry.tone} class="mt-1.5" />
                <span class="min-w-0 flex-1 text-[13px]">
                  <b class="font-semibold">{entry.what}</b> <span class="text-zinc-600">{entry.detail}</span>
                </span>
                <span class="whitespace-nowrap text-xs text-zinc-500">{formatDate(entry.at)}</span>
              </li>
            )}
          </For>
        </ol>
        <Show when={props.entries.length > SHOWN}>
          <p class="mt-1 text-xs text-zinc-500">And {props.entries.length - SHOWN} earlier.</p>
        </Show>
      </Show>
    </section>
  )
}

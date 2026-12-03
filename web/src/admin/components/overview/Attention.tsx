import { A } from "@solidjs/router"
import { createSignal, For, Show } from "solid-js"
import { relayName } from "@/shared/lib/api"
import Icon from "@/admin/components/Icon"
import { useProfiles } from "@/admin/components/Profiles"
import Name from "@/admin/components/tenants/Name"
import type { Attention as AttentionItem, AttentionLevel } from "@/admin/lib/overview"
import { shortAgo } from "@/admin/lib/time"

// How many items show before the rest are asked for.
const SHOWN = 7

const LEVEL_STYLES: Record<AttentionLevel, { tile: string; text: string }> = {
  critical: { tile: "bg-red-50 text-red-700", text: "text-red-700" },
  serious: { tile: "bg-orange-50 text-orange-700", text: "text-orange-700" },
  warning: { tile: "bg-yellow-50 text-yellow-700", text: "text-yellow-700" },
  info: { tile: "bg-zinc-100 text-zinc-700", text: "text-zinc-700" },
}

// What needs an admin, most serious first, each linking to where to deal with it.
export default function Attention(props: { items: AttentionItem[] }) {
  const profiles = useProfiles()
  const [expanded, setExpanded] = createSignal(false)
  const shown = () => (expanded() ? props.items : props.items.slice(0, SHOWN))

  return (
    <section aria-labelledby="attention" class="min-w-0 flex-[1_1_320px] rounded-[14px] border border-zinc-200 bg-white px-3 pb-2.5 pt-5">
      <div class="flex items-center gap-2 px-2">
        <h2 id="attention" class="text-[17px] font-semibold">
          Needs attention
        </h2>
        <span class="rounded-full bg-zinc-900 px-2 py-px text-xs font-semibold text-white">{props.items.length}</span>
      </div>
      <Show when={props.items.length > 0} fallback={<p class="px-2 py-8 text-center text-sm text-zinc-500">Nothing needs you right now.</p>}>
        <ul class="mt-3 flex flex-col">
          <For each={shown()}>
            {item => (
              <li>
                <A href={item.href} class="flex gap-3 rounded-[10px] px-2 py-[11px] text-zinc-900 hover:bg-zinc-50 hover:no-underline">
                  <span class={`flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-lg ${LEVEL_STYLES[item.level].tile}`}>
                    <Icon name={item.level} class="h-4 w-4" strokeWidth={2.2} />
                  </span>
                  <span class="min-w-0 flex-1">
                    <span class="flex justify-between gap-2">
                      <span class={`text-xs font-semibold ${LEVEL_STYLES[item.level].text}`}>{item.kind}</span>
                      <Show when={item.at}>{at => <span class="whitespace-nowrap text-xs text-zinc-600">{shortAgo(at())}</span>}</Show>
                    </span>
                    <span class="mt-px block truncate text-sm font-medium">
                      {item.subject.type === "tenant" ? (
                        <Name pubkey={item.subject.pubkey} profile={profiles()[item.subject.pubkey]} />
                      ) : (
                        relayName(item.subject.relay)
                      )}
                    </span>
                    <span class="mt-px block text-[12.5px] text-zinc-600">{item.detail}</span>
                  </span>
                </A>
              </li>
            )}
          </For>
        </ul>
        <Show when={props.items.length > SHOWN}>
          <button type="button" onClick={() => setExpanded(!expanded())} class="mx-2 mt-1 text-[13px] font-medium text-blue-800 hover:underline">
            {expanded() ? "Show fewer" : `Show all ${props.items.length}`}
          </button>
        </Show>
      </Show>
    </section>
  )
}

import { A } from "@solidjs/router"
import { For, Show } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { relayName, type Activity, type Plan, type Relay } from "@/shared/lib/api"
import Name from "@/admin/components/tenants/Name"
import Dot from "@/admin/components/Dot"
import { activityLabel, activityTone } from "@/admin/lib/history"
import { planName } from "@/admin/lib/relays"
import { shortAgo } from "@/admin/lib/time"

// Relays' activity across tenants, newest first: what happened, to which relay, on whose account.
export default function List(props: { activity: Activity[]; relays: Map<string, Relay>; plans: Plan[]; profiles: Record<string, ProfileContent | undefined>; empty: string }) {
  return (
    <Show when={props.activity.length > 0} fallback={<p class="py-6 text-center text-sm text-zinc-500">{props.empty}</p>}>
      <ul class="mt-3 flex flex-col">
        <For each={props.activity}>
          {item => {
            const relay = () => props.relays.get(item.relay_id)
            return (
              <li class="flex items-center gap-3 border-t border-zinc-100 py-2.5 first:border-t-0">
                <Dot tone={activityTone(item)} />
                <span class="min-w-0 flex-1 text-[13.5px]">
                  <b class="font-semibold">{activityLabel(item)}</b>
                  {" · "}
                  <A href={`/relays/${item.relay_id}`} class="text-blue-800 hover:underline">
                    {relay() ? relayName(relay()!) : item.relay_id}
                  </A>
                  <span class="text-zinc-600"> on {planName(item.snapshot.plan_id, props.plans)} · </span>
                  <A href={`/tenants/${item.tenant_pubkey}`} class="text-zinc-600 hover:underline">
                    <Name pubkey={item.tenant_pubkey} profile={props.profiles[item.tenant_pubkey]} />
                  </A>
                </span>
                <span class="whitespace-nowrap text-xs text-zinc-600" title={new Date(item.created_at * 1000).toLocaleString()}>
                  {shortAgo(item.created_at)}
                </span>
              </li>
            )
          }}
        </For>
      </ul>
    </Show>
  )
}

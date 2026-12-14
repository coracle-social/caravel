import { A } from "@solidjs/router"
import { createSignal, For, Show } from "solid-js"
import { canonicalHost, relayName, unwhitelistRelay, type Relay } from "@/shared/lib/api"
import LoadingState from "@/shared/components/LoadingState"
import { loaded } from "@/shared/lib/resource"
import { refetchWhitelist, whitelist } from "@/admin/lib/state"

// The relays on the moderation whitelist, ordered by id, each with a button that takes it off.
export default function List(props: { relays: Map<string, Relay> }) {
  const [busy, setBusy] = createSignal(false)
  const [failed, setFailed] = createSignal(false)

  const remove = async (relayId: string) => {
    setBusy(true)
    setFailed(false)
    try {
      await unwhitelistRelay(relayId)
      await refetchWhitelist()
    } catch {
      setFailed(true)
    } finally {
      setBusy(false)
    }
  }

  return (
    <>
      <Show when={whitelist.error}>
        <p class="text-center text-red-600">Failed to load the whitelist.</p>
      </Show>

      <Show when={whitelist.loading && !loaded(whitelist)}>
        <LoadingState message="Loading the whitelist..." />
      </Show>

      <Show when={loaded(whitelist)}>
        {relayIds => (
          <Show when={relayIds().length > 0} fallback={<p class="py-20 text-center text-gray-500">No relays are whitelisted.</p>}>
            <div class="space-y-3">
              <Show when={failed()}>
                <p class="text-right text-sm text-red-600">Couldn't remove the relay from the whitelist.</p>
              </Show>
              <ul class="divide-y divide-gray-100 rounded-lg border border-gray-200 bg-white">
                <For each={relayIds()}>
                  {relayId => (
                    <li class="flex items-center justify-between gap-3 px-4 py-3">
                      <A href={`/relays/${relayId}`} class="min-w-0 truncate text-sm font-medium text-gray-900 hover:underline">
                        <Show when={props.relays.get(relayId)} fallback={relayId}>
                          {relay => <>{relayName(relay())} · {canonicalHost(relay())}</>}
                        </Show>
                      </A>
                      <button
                        type="button"
                        class="shrink-0 rounded-lg border border-gray-300 bg-white px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 disabled:opacity-50"
                        onClick={() => void remove(relayId)}
                        disabled={busy()}
                      >
                        Remove
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </div>
          </Show>
        )}
      </Show>
    </>
  )
}

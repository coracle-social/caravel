import { createSignal, Show } from "solid-js"
import { unwhitelistRelay, whitelistRelay } from "@/shared/lib/api"
import { loaded } from "@/shared/lib/resource"
import { isWhitelisted, refetchWhitelist, whitelist } from "@/admin/lib/state"

// Puts a relay on the moderation whitelist or takes it off, showing whether it is on.
export default function Toggle(props: { relayId: string }) {
  const [busy, setBusy] = createSignal(false)
  const [failed, setFailed] = createSignal(false)

  const toggle = async () => {
    setBusy(true)
    setFailed(false)
    try {
      if (isWhitelisted(props.relayId)) {
        await unwhitelistRelay(props.relayId)
      } else {
        await whitelistRelay(props.relayId)
      }
      await refetchWhitelist()
    } catch {
      setFailed(true)
    } finally {
      setBusy(false)
    }
  }

  return (
    <span class="inline-flex shrink-0 items-center gap-2">
      <Show when={failed()}>
        <span class="text-xs text-red-600">Couldn't update the whitelist.</span>
      </Show>
      <button
        type="button"
        aria-pressed={isWhitelisted(props.relayId)}
        disabled={busy() || loaded(whitelist) === undefined}
        onClick={toggle}
        class={`inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-medium disabled:opacity-50 ${isWhitelisted(props.relayId) ? "border-blue-600 bg-blue-600 text-white hover:bg-blue-700" : "border-gray-300 bg-white text-gray-700 hover:bg-gray-50"}`}
      >
        {isWhitelisted(props.relayId) ? "Whitelisted" : "Whitelist relay"}
      </button>
    </span>
  )
}

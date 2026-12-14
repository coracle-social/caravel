import { Show } from "solid-js"
import type { NostrEvent } from "@/shared/lib/api"
import CopyNpub from "@/shared/components/CopyNpub"
import { kindLabel } from "@/shared/lib/kinds"
import { tagValue, tagValues } from "@/shared/lib/tags"

// What a reaction, repost or report points at: the kind its k tag names and the author its last p tag names, each when present.
export default function Target(props: { event: NostrEvent }) {
  const kind = tagValue(props.event, "k")
  const author = tagValues(props.event, "p").at(-1)

  return (
    <span class="inline-flex min-w-0 items-center gap-1.5">
      <Show when={kind}>
        <span class="inline-flex items-center rounded-full border border-gray-200 bg-gray-50 px-2.5 py-0.5 text-xs font-medium text-gray-700">
          {kindLabel(Number(kind))}
        </span>
      </Show>
      <Show when={author}>
        {(pubkey) => <CopyNpub pubkey={pubkey()} class="text-gray-900" />}
      </Show>
    </span>
  )
}

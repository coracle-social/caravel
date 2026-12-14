import Target from "@/admin/components/moderation/Target"
import type { NostrEvent } from "@/shared/lib/api"

// A reaction (NIP-25): its emoji or text, where an empty one is a like, and what it reacts to.
export default function Reaction(props: { event: NostrEvent }) {
  return (
    <p class="flex flex-wrap items-center gap-1.5 text-sm text-gray-700">
      <span class="break-all text-lg leading-none text-gray-900">{props.event.content.trim() || "+"}</span>
      on
      <Target event={props.event} />
    </p>
  )
}

import { Show } from "solid-js"
import Content from "@/admin/components/moderation/Content"
import type { NostrEvent } from "@/shared/lib/api"
import { tagValue } from "@/shared/lib/tags"

// A note, comment, thread or chat message: its title when it has one, then its text.
export default function Note(props: { event: NostrEvent }) {
  return (
    <div class="space-y-1">
      <Show when={tagValue(props.event, "title")}>
        {(title) => <p class="text-sm font-medium text-gray-900">{title()}</p>}
      </Show>
      <Content content={props.event.content} tags={props.event.tags} />
    </div>
  )
}

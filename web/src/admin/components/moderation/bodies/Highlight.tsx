import { Show } from "solid-js"
import Content from "@/admin/components/moderation/Content"
import type { NostrEvent } from "@/shared/lib/api"
import Link from "@/shared/components/Link"
import NoteContent from "@/shared/components/NoteContent"
import { tagValue } from "@/shared/lib/tags"

// A highlight (NIP-84): the passage it quotes, the comment it adds, and the page it quotes from.
export default function Highlight(props: { event: NostrEvent }) {
  return (
    <div class="space-y-2">
      <blockquote class="border-l-2 border-gray-300 pl-3">
        <Content content={props.event.content} tags={props.event.tags} />
      </blockquote>
      <Show when={tagValue(props.event, "comment")}>
        {(comment) => <NoteContent content={comment()} tags={props.event.tags} />}
      </Show>
      <Show when={tagValue(props.event, "r")}>
        {(source) => (
          <p class="truncate text-xs text-gray-500">
            From <Link url={source()}>{source()}</Link>
          </p>
        )}
      </Show>
    </div>
  )
}

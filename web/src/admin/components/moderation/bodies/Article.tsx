import { Show } from "solid-js"
import Content from "@/admin/components/moderation/Content"
import type { NostrEvent } from "@/shared/lib/api"
import Link from "@/shared/components/Link"
import { tagValue } from "@/shared/lib/tags"

// A long-form article (NIP-23): its title, summary and image, then its text.
export default function Article(props: { event: NostrEvent }) {
  return (
    <div class="space-y-2">
      <Show when={tagValue(props.event, "title")}>
        {(title) => <p class="text-sm font-medium text-gray-900">{title()}</p>}
      </Show>
      <Show when={tagValue(props.event, "summary")}>
        {(summary) => <p class="line-clamp-3 text-sm text-gray-500">{summary()}</p>}
      </Show>
      <Show when={tagValue(props.event, "image")}>
        {(image) => (
          <p class="truncate text-xs text-gray-500">
            Image: <Link url={image()}>{image()}</Link>
          </p>
        )}
      </Show>
      <Content content={props.event.content} tags={props.event.tags} />
    </div>
  )
}

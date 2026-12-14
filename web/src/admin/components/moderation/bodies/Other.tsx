import { For, Show } from "solid-js"
import { countBy, sortBy } from "@welshman/lib"
import Content from "@/admin/components/moderation/Content"
import type { NostrEvent } from "@/shared/lib/api"

// Any other event: its content, and how many tags of each name it has.
export default function Other(props: { event: NostrEvent }) {
  const tagCounts = sortBy(([, count]) => -count, countBy(tag => tag[0], props.event.tags))

  return (
    <div class="space-y-2">
      <Content content={props.event.content} tags={props.event.tags} />
      <Show when={tagCounts.length}>
        <div class="flex flex-wrap gap-1.5">
          <For each={tagCounts}>
            {([name, count]) => (
              <span class="inline-flex items-center rounded-full border border-gray-200 bg-gray-50 px-2 py-0.5 text-xs text-gray-600">
                {name} × {count.toLocaleString()}
              </span>
            )}
          </For>
        </div>
      </Show>
    </div>
  )
}

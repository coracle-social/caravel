import { For, Show } from "solid-js"
import Content from "@/admin/components/moderation/Content"
import type { NostrEvent } from "@/shared/lib/api"
import Link from "@/shared/components/Link"
import type { FileMetadata } from "@/shared/lib/files"
import { formatBytes } from "@/shared/lib/format"
import { tagValue } from "@/shared/lib/tags"

// A picture, video or file event (NIP-68, NIP-71, NIP-94): its title, its description, and each file it describes as a link with its type, dimensions, size and alt text.
export default function Files(props: { event: NostrEvent; files: FileMetadata[] }) {
  return (
    <div class="space-y-2">
      <Show when={tagValue(props.event, "title")}>
        {(title) => <p class="text-sm font-medium text-gray-900">{title()}</p>}
      </Show>
      <Content content={props.event.content} tags={props.event.tags} />
      <ul class="space-y-1.5">
        <For each={props.files}>
          {(file) => {
            const bytes = Number(file.get("size"))
            const size = bytes > 0 ? formatBytes(bytes) : undefined
            const details = [file.get("m"), file.get("dim"), size].filter(Boolean).join(" · ")

            return (
              <li class="min-w-0 text-sm">
                <Show when={file.get("url")}>
                  {(url) => (
                    <p class="truncate">
                      <Link url={url()}>{url()}</Link>
                    </p>
                  )}
                </Show>
                <Show when={details}>
                  <p class="text-xs text-gray-500">{details}</p>
                </Show>
                <Show when={file.get("alt")}>
                  {(alt) => <p class="text-xs italic text-gray-500">{alt()}</p>}
                </Show>
              </li>
            )
          }}
        </For>
      </ul>
    </div>
  )
}

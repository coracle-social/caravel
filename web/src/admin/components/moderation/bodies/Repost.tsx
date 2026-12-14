import Content from "@/admin/components/moderation/Content"
import Target from "@/admin/components/moderation/Target"
import type { NostrEvent } from "@/shared/lib/api"

// A repost (NIP-18 kinds 6 and 16): what it reposts, and the reposted event its content embeds.
export default function Repost(props: { event: NostrEvent }) {
  return (
    <div class="space-y-2">
      <p class="flex flex-wrap items-center gap-1.5 text-sm text-gray-700">
        Reposts
        <Target event={props.event} />
      </p>
      <Content content={props.event.content} tags={props.event.tags} />
    </div>
  )
}

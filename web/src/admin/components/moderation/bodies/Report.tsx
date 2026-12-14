import { Show } from "solid-js"
import Content from "@/admin/components/moderation/Content"
import Target from "@/admin/components/moderation/Target"
import type { NostrEvent } from "@/shared/lib/api"
import { reportReason } from "@/shared/lib/reports"

// A report (NIP-56): its reason, what it reports, and what the reporter adds.
export default function Report(props: { event: NostrEvent }) {
  const reason = reportReason(props.event)

  return (
    <div class="space-y-2">
      <p class="flex flex-wrap items-center gap-1.5 text-sm text-gray-700">
        <Show when={reason}>
          <span class="rounded-full bg-red-50 px-2 py-0.5 text-xs font-medium text-red-700">{reason}</span>
        </Show>
        Reports
        <Target event={props.event} />
      </p>
      <Content content={props.event.content} tags={props.event.tags} />
    </div>
  )
}

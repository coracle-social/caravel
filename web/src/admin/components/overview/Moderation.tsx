import { A } from "@solidjs/router"
import { createMemo, For, Show } from "solid-js"
import { uniq } from "@welshman/lib"
import Avatar from "@/shared/components/Avatar"
import { relayName, type ModerationPage, type Relay, type Upload } from "@/shared/lib/api"
import { formatBytes } from "@/shared/lib/format"
import { kindLabel } from "@/shared/lib/kinds"
import { useProfileMetadataMap } from "@/shared/lib/profiles"
import Card from "@/admin/components/Card"
import Preview from "@/admin/components/moderation/Preview"
import Name from "@/admin/components/tenants/Name"
import { shortAgo } from "@/admin/lib/time"

const UPLOADS_SHOWN = 6
const EVENTS_SHOWN = 4

// The unmoderated items, with the latest uploads and legible events among them.
export default function Moderation(props: { page: ModerationPage | undefined; loading: boolean; failed: boolean; relays: Map<string, Relay> }) {
  const items = () => props.page?.items ?? []
  const uploads = createMemo(() =>
    items().flatMap(item => (item.type === "upload" ? [{ relayId: item.relay_id, seenAt: item.seen_at, upload: item.data as Upload }] : [])),
  )
  const latestEvents = createMemo(() =>
    items()
      .flatMap(item => (item.type === "event" && item.is_legible ? [item] : []))
      .slice(0, EVENTS_SHOWN)
      .map(item => ({ relayId: item.relay_id, seenAt: item.seen_at, event: item.data })),
  )
  const authors = useProfileMetadataMap(() => uniq(latestEvents().map(entry => entry.event.pubkey)))
  const plus = () => (props.page?.truncated ? "+" : "")
  const relayLabel = (id: string) => {
    const relay = props.relays.get(id)
    return relay ? relayName(relay) : id
  }

  const note = () => {
    if (props.loading) return "Loading…"
    if (props.failed) return "Couldn't load the feed."
    const relayCount = uniq(items().map(item => item.relay_id)).length
    return `${(items().length - uploads().length).toLocaleString()}${plus()} events and ${uploads().length.toLocaleString()}${plus()} uploads to review on ${relayCount} ${relayCount === 1 ? "relay" : "relays"}`
  }

  const emptyEventsText = () => {
    if (props.loading) return "Loading…"
    if (items().length > uploads().length) return "Only illegible events to review."
    return "Nothing to moderate."
  }

  return (
    <Card title="Moderation" note={note()} link={{ href: "/moderation", label: "Open feed" }} class="flex-[1_1_460px]">
      <Show when={uploads().length > 0}>
        <h3 class="mb-2 mt-4 text-xs font-semibold uppercase tracking-wider text-zinc-600">Latest uploads</h3>
        <div class="grid grid-cols-3 gap-2 sm:grid-cols-6">
          <For each={uploads().slice(0, UPLOADS_SHOWN)}>
            {entry => (
              <div class="flex min-w-0 flex-col gap-1" title={`${entry.upload.type} on ${relayLabel(entry.relayId)}`}>
                <Preview upload={entry.upload} relayId={entry.relayId} class="aspect-square w-full rounded-lg" />
                <span class="truncate text-[11px] text-zinc-600">
                  {props.relays.get(entry.relayId)?.subdomain ?? entry.relayId} · {formatBytes(entry.upload.size)}
                </span>
              </div>
            )}
          </For>
        </div>
      </Show>
      <h3 class="mb-1 mt-[18px] text-xs font-semibold uppercase tracking-wider text-zinc-600">Latest events</h3>
      <Show when={latestEvents().length > 0} fallback={<p class="py-6 text-center text-sm text-zinc-500">{emptyEventsText()}</p>}>
        <ul>
          <For each={latestEvents()}>
            {entry => (
              <li class="flex gap-2.5 border-t border-zinc-100 py-[11px]">
                <Avatar profile={authors()[entry.event.pubkey]} pubkey={entry.event.pubkey} class="h-7 w-7 shrink-0" fallbackClass="bg-zinc-400 text-[11px] font-semibold text-white" />
                <span class="min-w-0 flex-1">
                  <span class="flex items-center gap-2">
                    <Name pubkey={entry.event.pubkey} profile={authors()[entry.event.pubkey]} class="truncate text-[13px] font-semibold" />
                    <span class="shrink-0 rounded-full border border-zinc-200 bg-zinc-50 px-[7px] text-[11px] text-zinc-700">{kindLabel(entry.event.kind)}</span>
                    <span class="ml-auto whitespace-nowrap text-xs text-zinc-600">{shortAgo(entry.seenAt)}</span>
                  </span>
                  <span class={`mt-[3px] line-clamp-2 block break-words text-[13.5px] leading-snug text-zinc-800 ${entry.event.content.trim() ? "" : "italic text-zinc-500"}`}>
                    {entry.event.kind === 0 ? "Updated their profile" : entry.event.content.trim() || "No content"}
                  </span>
                  <A href={`/moderation?relay=${entry.relayId}`} class="mt-[3px] inline-block text-xs text-zinc-600 hover:underline">
                    {relayLabel(entry.relayId)}
                  </A>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </Card>
  )
}

import { A } from "@solidjs/router"
import { Show } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { canonicalHost, relayName, type ModerationItem, type Relay } from "@/shared/lib/api"
import Body from "@/admin/components/moderation/Body"
import Preview from "@/admin/components/moderation/Preview"
import Thumbnails from "@/admin/components/moderation/Thumbnails"
import Toggle from "@/admin/components/whitelist/Toggle"
import Avatar from "@/shared/components/Avatar"
import CopyNpub from "@/shared/components/CopyNpub"
import { profileName } from "@/shared/lib/profiles"
import { formatBytes, formatTimeAgo } from "@/shared/lib/format"
import { kindLabel } from "@/shared/lib/kinds"

type ItemProps = {
  item: ModerationItem
  relay?: Relay
  metadata?: ProfileContent
  // It waits for review, so it carries an Unmoderated badge.
  isUnmoderated?: boolean
}

export default function Item(props: ItemProps) {
  const displayName = () => profileName(props.metadata)
  const label = () =>
    props.item.type === "upload"
      ? "Upload"
      : kindLabel(props.item.data.kind)

  return (
    <article class="rounded-lg border border-gray-200 bg-white p-4">
      <div class="flex items-start justify-between gap-3">
        <div class="flex min-w-0 items-center gap-2">
          <Avatar profile={props.metadata} pubkey={props.item.data.pubkey} class="h-7 w-7 flex-shrink-0" fallbackClass="bg-gray-200 text-[11px] text-gray-500" />
          <div class="min-w-0">
            <Show when={displayName()}>
              <p class="truncate text-sm font-medium text-gray-900">{displayName()}</p>
            </Show>
            <CopyNpub pubkey={props.item.data.pubkey} class="text-xs text-gray-500" />
          </div>
        </div>
        <div class="flex shrink-0 items-center gap-2">
          <Show when={props.isUnmoderated}>
            <span class="inline-flex items-center rounded-full border border-amber-200 bg-amber-50 px-2.5 py-0.5 text-xs font-medium text-amber-800">
              Unmoderated
            </span>
          </Show>
          <span class="inline-flex items-center rounded-full border border-gray-200 bg-gray-50 px-2.5 py-0.5 text-xs font-medium text-gray-700">
            {label()}
          </span>
          <span class="text-xs text-gray-500">{formatTimeAgo(props.item.seen_at)}</span>
        </div>
      </div>

      <Show when={props.item.type === "event" ? props.item.data : undefined}>
        {(event) => (
          <div class="mt-3 space-y-3">
            <Thumbnails event={event()} />
            <Body event={event()} />
          </div>
        )}
      </Show>

      <Show when={props.item.type === "upload" ? props.item.data : undefined}>
        {(upload) => (
          <div class="mt-3 flex items-start gap-3">
            <Preview upload={upload()} relayId={props.item.relay_id} />
            <div class="min-w-0 text-sm">
              <a href={upload().url} target="_blank" rel="noreferrer" class="block truncate text-blue-600 hover:underline">
                {upload().sha256}
              </a>
              <p class="text-xs text-gray-500">
                {upload().type || "unknown type"} · {formatBytes(upload().size)}
              </p>
            </div>
          </div>
        )}
      </Show>

      <div class="mt-3 flex items-center justify-between gap-3 border-t border-gray-100 pt-3">
        <A href={`/relays/${props.item.relay_id}`} class="min-w-0 truncate text-xs text-gray-500 hover:text-gray-900 hover:underline">
          <Show when={props.relay} fallback={props.item.relay_id}>
            {(relay) => <>{relayName(relay())} · {canonicalHost(relay())}</>}
          </Show>
        </A>
        <Toggle relayId={props.item.relay_id} />
      </div>
    </article>
  )
}

import { Show } from "solid-js"
import type { NostrEvent } from "@/shared/lib/api"
import Avatar from "@/shared/components/Avatar"
import Link from "@/shared/components/Link"
import NoteContent from "@/shared/components/NoteContent"
import { parseProfile, profileName } from "@/shared/lib/profiles"

// A profile (kind 0): the picture, name, NIP-05 address, website and about its JSON gives.
export default function Profile(props: { event: NostrEvent }) {
  const profile = parseProfile(props.event.content)

  return (
    <div class="flex items-start gap-3">
      <Avatar profile={profile} pubkey={props.event.pubkey} class="h-12 w-12 flex-shrink-0" fallbackClass="bg-gray-200 text-sm text-gray-500" />
      <div class="min-w-0 space-y-1">
        <Show when={profileName(profile)}>
          {(name) => <p class="truncate text-sm font-medium text-gray-900">{name()}</p>}
        </Show>
        <Show when={profile.nip05}>
          {(nip05) => <p class="truncate text-xs text-gray-500">{nip05()}</p>}
        </Show>
        <Show when={profile.website}>
          {(website) => (
            <p class="truncate text-xs">
              <Link url={website()}>{website()}</Link>
            </p>
          )}
        </Show>
        <Show when={profile.about}>
          {(about) => <NoteContent content={about()} tags={props.event.tags} />}
        </Show>
      </div>
    </div>
  )
}

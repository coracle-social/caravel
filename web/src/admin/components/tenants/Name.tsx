import { Show } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { profileName } from "@/shared/lib/profiles"
import { shortenNpub } from "@/shared/lib/pubkey"

// A tenant's profile name, or their shortened npub until it loads or if it has none.
export default function Name(props: { pubkey: string; profile: ProfileContent | undefined; class?: string }) {
  return (
    <Show when={profileName(props.profile)} fallback={<span class={`font-mono text-[0.92em] ${props.class ?? ""}`}>{shortenNpub(props.pubkey)}</span>}>
      {name => <span class={props.class}>{name()}</span>}
    </Show>
  )
}

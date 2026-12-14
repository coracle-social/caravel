import type { NostrEvent } from "@/shared/lib/api"
import { tagValues } from "@/shared/lib/tags"

// A follow list (NIP-02), as how many accounts it follows.
export default function Follows(props: { event: NostrEvent }) {
  const count = tagValues(props.event, "p").length

  return (
    <p class="text-sm text-gray-700">
      Follows {count.toLocaleString()} {count === 1 ? "account" : "accounts"}
    </p>
  )
}

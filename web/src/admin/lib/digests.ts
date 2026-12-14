import type { ModerationItem } from "@/shared/lib/api"

// A run of consecutive illegible events in the feed, which admins see and review as one card.
export type Digest = { type: "digest"; items: Extract<ModerationItem, { type: "event" }>[] }

// The feed's items with each run of consecutive illegible events folded into a digest, reusing the digest in previous that covers the same items so its card keeps its state.
export function collapse(items: ModerationItem[], previous: (ModerationItem | Digest)[]): (ModerationItem | Digest)[] {
  const entries: (ModerationItem | Digest)[] = []
  for (const item of items) {
    const lastEntry = entries.at(-1)
    if (item.type !== "event" || item.is_legible) {
      entries.push(item)
    } else if (lastEntry?.type === "digest") {
      lastEntry.items.push(item)
    } else {
      entries.push({ type: "digest", items: [item] })
    }
  }

  const previousDigests = new Map<ModerationItem, Digest>()
  for (const entry of previous) {
    if (entry.type === "digest") previousDigests.set(entry.items[0], entry)
  }

  return entries.map(entry => {
    if (entry.type !== "digest") return entry
    const match = previousDigests.get(entry.items[0])
    const isSame = match !== undefined && match.items.length === entry.items.length && match.items.every((item, index) => item === entry.items[index])
    return isSame ? match : entry
  })
}

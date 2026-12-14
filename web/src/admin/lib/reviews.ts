import { createSignal } from "solid-js"
import { batch, chunk } from "@welshman/lib"
import { reviewModeration, type ModerationItem } from "@/shared/lib/api"

// An item as a review names it: an event by relay and id, an upload by relay and blob, since relays share content.
export const itemKey = (item: ModerationItem) =>
  item.type === "upload" ? `${item.relay_id}:${item.data.sha256}` : `${item.relay_id}:${item.data.id}`

// Marks items reviewed for every admin, sending each that awaits review once, and remembers which ones it marked.
export function createReviews(isAwaitingReview: (item: ModerationItem) => boolean) {
  const [reviewed, setReviewed] = createSignal(new Set<string>())
  const [failed, setFailed] = createSignal(false)
  const sent = new Set<string>()

  // Whether an item awaits review and this page hasn't marked it.
  const isPending = (item: ModerationItem) => isAwaitingReview(item) && !reviewed().has(itemKey(item))

  // Whether an item awaits review and isn't yet sent, counting it as sent if so.
  const claim = (item: ModerationItem) => {
    const key = itemKey(item)
    if (!isAwaitingReview(item) || sent.has(key)) return false
    sent.add(key)
    return true
  }

  const send = async (items: ModerationItem[]) => {
    const keys = items.map(itemKey)
    try {
      await reviewModeration(items)
      setReviewed(prev => new Set([...prev, ...keys]))
      setFailed(false)
    } catch {
      for (const key of keys) sent.delete(key)
      setFailed(true)
    }
  }

  const queue = batch(500, (items: ModerationItem[]) => void send(items))

  const review = (item: ModerationItem) => {
    if (claim(item)) queue(item)
  }

  const reviewAll = (items: ModerationItem[]) => {
    for (const part of chunk(1000, items.filter(claim))) void send(part)
  }

  return { review, reviewAll, isPending, failed }
}

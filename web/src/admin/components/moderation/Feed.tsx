import { createMemo, createSignal, For, onMount, Show } from "solid-js"
import { partition, uniq } from "@welshman/lib"
import { canonicalHost, relayName, type ModerationItem, type ModerationPage, type Relay } from "@/shared/lib/api"
import LoadingState from "@/shared/components/LoadingState"
import Dwell from "@/admin/components/Dwell"
import Digest from "@/admin/components/moderation/Digest"
import Item from "@/admin/components/moderation/Item"
import { collapse, type Digest as DigestEntry } from "@/admin/lib/digests"
import { createReviews, itemKey } from "@/admin/lib/reviews"
import { isAwaitingReview } from "@/admin/lib/state"
import { fuzzySearch } from "@/shared/lib/search"
import { useProfileMetadataMap } from "@/shared/lib/profiles"

// One listing of the moderation feed, paged back by `until`, with each run of illegible events folded into a digest, which marks what each card shows reviewed once the card has been on screen for a second.
export default function Feed(props: {
  load: (until?: number) => Promise<ModerationPage>
  emptyText: string
  query: string
  relayId?: string
  relays: Map<string, Relay>
  // Which items to badge Unmoderated, where the listing mixes them with others.
  isUnmoderated?: (item: ModerationItem) => boolean
}) {
  const [items, setItems] = createSignal<ModerationItem[]>([])
  const [loading, setLoading] = createSignal(false)
  const [error, setError] = createSignal<unknown>()
  const [exhausted, setExhausted] = createSignal(false)
  const reviews = createReviews(isAwaitingReview)
  const metadata = useProfileMetadataMap(() => uniq(items().map(item => item.data.pubkey)))

  const loadMore = async () => {
    if (loading() || exhausted()) return

    setLoading(true)
    setError(undefined)

    try {
      const existing = items()
      const page = await props.load(existing[existing.length - 1]?.seen_at)

      // `until` is inclusive, so a page repeats the items that share its last second.
      const seen = new Set(existing.map(itemKey))
      const fresh = page.items.filter(item => !seen.has(itemKey(item)))

      setItems(prev => [...prev, ...fresh])

      // Done when the feed is covered, or a whole page shares one second.
      if (!page.truncated || fresh.length === 0) setExhausted(true)
    } catch (e) {
      setError(e)
    } finally {
      setLoading(false)
    }
  }

  onMount(() => void loadMore())

  // Filters what has loaded, so paging back can find more matches.
  const filtered = createMemo(() => {
    const relayId = props.relayId
    const matching = items().filter(item => !relayId || item.relay_id === relayId)
    const q = props.query.trim()

    if (!q) return matching

    // Hosts match exactly, since relays share a domain that a fuzzy match would find on all of them.
    const isOnHost = (item: ModerationItem) => {
      const relay = props.relays.get(item.relay_id)
      return relay !== undefined && [canonicalHost(relay), relay.custom_domain].some(host => host.toLowerCase().includes(q.toLowerCase()))
    }
    const [onHost, others] = partition(isOnHost, matching)

    const searchable = others.map(item => {
      const relay = props.relays.get(item.relay_id)
      let content = ""
      if (item.type === "upload") content = `${item.data.type} ${item.data.sha256}`
      else if (item.is_legible) content = item.data.content

      return {
        item,
        pubkey: item.data.pubkey,
        author: metadata()[item.data.pubkey]?.name ?? metadata()[item.data.pubkey]?.display_name ?? "",
        relay: relay ? relayName(relay) : item.relay_id,
        content,
      }
    })

    return [...onHost, ...fuzzySearch(searchable, ["pubkey", "author", "relay", "content"], q).map(result => result.item)]
  })

  const entries = createMemo<(ModerationItem | DigestEntry)[]>(previous => collapse(filtered(), previous), [])

  const hasPending = () => filtered().some(reviews.isPending)

  const itemCard = (item: ModerationItem) => {
    const card = (
      <Item
        item={item}
        relay={props.relays.get(item.relay_id)}
        metadata={metadata()[item.data.pubkey]}
        isUnmoderated={props.isUnmoderated?.(item)}
      />
    )
    return (
      <Show when={isAwaitingReview(item)} fallback={card}>
        <Dwell ms={1000} onDwell={() => reviews.review(item)}>
          {card}
        </Dwell>
      </Show>
    )
  }

  const digestCard = (digest: DigestEntry) => {
    const card = (
      <Digest digest={digest} relays={props.relays} metadata={metadata()} isUnmoderated={digest.items.some(item => props.isUnmoderated?.(item))} />
    )
    return (
      <Show when={digest.items.some(isAwaitingReview)} fallback={card}>
        <Dwell ms={1000} onDwell={() => reviews.reviewAll(digest.items)}>
          {card}
        </Dwell>
      </Show>
    )
  }

  return (
    <>
      <Show when={error() && items().length === 0}>
        <p class="text-center text-red-600">Failed to load moderation feed.</p>
      </Show>

      <Show when={loading() && items().length === 0}>
        <LoadingState message="Loading recent activity..." />
      </Show>

      <Show when={items().length > 0 || (!loading() && !error())}>
        <Show when={filtered().length > 0} fallback={<p class="py-20 text-center text-gray-500">{props.emptyText}</p>}>
          <div class="space-y-3">
            <div class="flex items-center justify-end gap-3">
              <Show when={reviews.failed()}>
                <p class="text-sm text-red-600">Couldn't mark items reviewed.</p>
              </Show>
              <button
                type="button"
                class="rounded-lg border border-gray-300 bg-white px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 disabled:opacity-50"
                onClick={() => reviews.reviewAll(filtered())}
                disabled={!hasPending()}
              >
                Mark all seen
              </button>
            </div>
            <ul class="space-y-3">
              <For each={entries()}>
                {entry => <li>{entry.type === "digest" ? digestCard(entry) : itemCard(entry)}</li>}
              </For>
            </ul>
          </div>
        </Show>
      </Show>

      <Show when={items().length > 0}>
        <div class="mt-6 text-center">
          <Show when={error()}>
            <p class="mb-3 text-sm text-red-600">Failed to load more.</p>
          </Show>
          <Show
            when={!exhausted()}
            fallback={
              <Show when={filtered().length > 0}>
                <p class="text-sm text-gray-500">That's everything.</p>
              </Show>
            }
          >
            <button
              type="button"
              class="rounded-lg border border-gray-300 bg-white px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50 disabled:opacity-50"
              onClick={loadMore}
              disabled={loading()}
            >
              {loading() ? "Loading..." : "Load more"}
            </button>
          </Show>
        </div>
      </Show>
    </>
  )
}

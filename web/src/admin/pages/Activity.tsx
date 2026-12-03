import { createMemo, createSignal, onMount, Show } from "solid-js"
import { listActivity, type Activity as ActivityItem } from "@/shared/lib/api"
import { formatError } from "@/shared/lib/format"
import { loaded } from "@/shared/lib/resource"
import { plans } from "@/shared/lib/state"
import List from "@/admin/components/activity/List"
import Page from "@/admin/components/Page"
import { useProfiles } from "@/admin/components/Profiles"
import { relays } from "@/admin/lib/state"

const PAGE_SIZE = 100

// Every relay's activity across the platform, newest first, a page at a time.
export default function Activity() {
  const profiles = useProfiles()
  const [items, setItems] = createSignal<ActivityItem[]>([])
  const [loading, setLoading] = createSignal(false)
  const [error, setError] = createSignal<string>()
  const [exhausted, setExhausted] = createSignal(false)
  const relaysById = createMemo(() => new Map((loaded(relays) ?? []).map(relay => [relay.id, relay])))

  async function loadMore() {
    if (loading() || exhausted()) return
    setLoading(true)
    setError(undefined)
    try {
      const page = await listActivity({ limit: PAGE_SIZE, before: items()[items().length - 1]?.id })
      setItems([...items(), ...page])
      if (page.length < PAGE_SIZE) setExhausted(true)
    } catch (e) {
      setError(formatError(e, "Couldn't load activity."))
    } finally {
      setLoading(false)
    }
  }

  onMount(() => void loadMore())

  return (
    <Page title="Activity log" subtitle="Relays created, changed, paused, marked delinquent and deleted, newest first">
      <section class="rounded-[14px] border border-zinc-200 bg-white px-5 pb-4 pt-2">
        <List activity={items()} relays={relaysById()} plans={plans()} profiles={profiles()} empty={loading() ? "Loading…" : "No activity yet."} />
        <div class="mt-3 text-center">
          <Show when={error()}>{message => <p class="mb-2 text-sm text-red-600">{message()}</p>}</Show>
          <Show when={!exhausted()} fallback={<Show when={items().length > 0}><p class="text-sm text-zinc-500">That's everything.</p></Show>}>
            <Show when={items().length > 0 || error()}>
              <button type="button" onClick={loadMore} disabled={loading()} class="rounded-lg border border-zinc-300 bg-white px-4 py-2 text-sm font-medium text-zinc-700 hover:bg-zinc-50 disabled:opacity-50">
                {loading() ? "Loading…" : "Load more"}
              </button>
            </Show>
          </Show>
        </div>
      </section>
    </Page>
  )
}

import { createMemo, createSignal, Show } from "solid-js"
import { useSearchParams } from "@solidjs/router"
import { listModeration, relayHost, type ModerationStatus } from "@/shared/lib/api"
import Feed from "@/admin/components/moderation/Feed"
import List from "@/admin/components/whitelist/List"
import Page from "@/admin/components/Page"
import Tabs from "@/admin/components/Tabs"
import SearchInput from "@/shared/components/SearchInput"
import { loaded } from "@/shared/lib/resource"
import { isAwaitingReview, relays } from "@/admin/lib/state"

export default function Moderation() {
  const [view, setView] = createSignal<ModerationStatus | "whitelisted">("unmoderated")
  const status = (): ModerationStatus | undefined => {
    const current = view()
    return current === "whitelisted" ? undefined : current
  }
  const [query, setQuery] = createSignal("")
  const [searchParams, setSearchParams] = useSearchParams<{ relay?: string }>()

  const relaysById = createMemo(() => new Map((loaded(relays) ?? []).map(relay => [relay.id, relay])))
  const relayFilter = () => searchParams.relay
  const relayFilterLabel = () => {
    const id = relayFilter() ?? ""
    const relay = relaysById().get(id)
    return relay ? relayHost(relay) : id
  }

  return (
    <Page title="Moderation" subtitle="Events and uploads on relays not owned by admins, newest first">
      <div class="max-w-4xl space-y-6">
        <div class="space-y-3">
          <Tabs
            label="Which items"
            tabs={[
              { value: "unmoderated", label: "Unmoderated" },
              { value: "all", label: "All" },
              { value: "whitelisted", label: "Whitelisted" },
            ]}
            selected={view()}
            onSelect={setView}
          />
          <Show when={status()}>
            <SearchInput value={query()} onInput={setQuery} placeholder="Search content, author, or relay..." />
            <Show when={relayFilter()}>
              <div>
                <span class="inline-flex items-center gap-2 rounded-lg bg-gray-100 px-3 py-1.5 text-sm text-gray-700">
                  {relayFilterLabel()}
                  <button
                    type="button"
                    class="text-gray-500 hover:text-gray-900"
                    aria-label="Show every relay"
                    onClick={() => setSearchParams({ relay: undefined })}
                  >
                    ×
                  </button>
                </span>
              </div>
            </Show>
          </Show>
        </div>

        {/* Keyed, so switching tabs starts a new feed and a response for the old one can't land in it. */}
        <Show when={status()} keyed fallback={<List relays={relaysById()} />}>
          {status => (
            <Feed
              load={until => listModeration({ status, until })}
              emptyText={status === "unmoderated" ? "Nothing to moderate." : "Nothing yet."}
              isUnmoderated={status === "all" ? isAwaitingReview : undefined}
              query={query()}
              relayId={relayFilter()}
              relays={relaysById()}
            />
          )}
        </Show>
      </div>
    </Page>
  )
}

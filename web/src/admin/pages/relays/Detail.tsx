import { useParams } from "@solidjs/router"
import { For, Show } from "solid-js"
import ActivityFeed from "@/shared/components/ActivityFeed"
import BackLink from "@/shared/components/BackLink"
import RelayDetailCard from "@/shared/components/RelayDetailCard"
import ResourceState from "@/shared/components/ResourceState"
import { formatBytes } from "@/shared/lib/format"
import { useRelay, useRelayActivity, useRelayMembers } from "@/shared/lib/relays"
import { loaded } from "@/shared/lib/resource"
import useMinLoading from "@/shared/lib/useMinLoading"
import useRelayActions from "@/shared/lib/useRelayActions"
import Bars from "@/admin/components/Bars"
import Page from "@/admin/components/Page"
import Toggle from "@/admin/components/whitelist/Toggle"
import { eventTotal } from "@/admin/lib/relays"
import { range, refreshAll, stats } from "@/admin/lib/state"
import { shortAgo } from "@/admin/lib/time"

export default function Detail() {
  const params = useParams()
  const relayId = () => params.id ?? ""
  const [relay, actions] = useRelay(relayId)
  const [members, { refetch: refetchMembers }] = useRelayMembers(relayId)
  const loading = useMinLoading(() => relay.loading && !relay())
  const [activity] = useRelayActivity(relayId)
  const { busy, deactivate, reactivate, erase, purge, toggle } = useRelayActions(relayId, relay, actions)
  const relayStats = () => (loaded(stats) ?? []).find(entry => entry.relay_id === relayId())

  // Changes made here show on the overview and lists too.
  const refreshing = <T,>(action: () => Promise<T>) => async () => {
    await action()
    void refreshAll()
  }

  return (
    <Page title="Relay" before={<BackLink label="Back" />}>
      <ResourceState loading={loading()} error={relay.error} loadingText="Loading relay..." errorText="Failed to load relay." />
      <Show when={relayStats()}>
        {figures => (
          <section aria-label="How the relay is used" class="grid grid-cols-[repeat(auto-fit,minmax(170px,1fr))] gap-3.5">
            <For
              each={[
                { label: "Members", value: figures().members.toLocaleString() },
                { label: `Events, ${range().label}`, value: eventTotal(figures()).toLocaleString() },
                { label: "Storage", value: figures().storage_bytes ? formatBytes(figures().storage_bytes) : "None" },
                { label: "Last event", value: figures().last_event_at ? shortAgo(figures().last_event_at!) : "Never" },
              ]}
            >
              {figure => (
                <div class="rounded-xl border border-zinc-200 bg-white px-4 py-3.5">
                  <p class="text-[13px] font-medium text-zinc-600">{figure.label}</p>
                  <p class="mt-1 text-2xl font-bold tabular-nums">{figure.value}</p>
                </div>
              )}
            </For>
            <div class="rounded-xl border border-zinc-200 bg-white px-4 py-3.5">
              <p class="mb-2 text-[13px] font-medium text-zinc-600">Events by day</p>
              <Bars values={figures().events} class="bg-blue-600" label={`${eventTotal(figures())} events by day`} />
            </div>
          </section>
        )}
      </Show>
      <Show when={!loading() && loaded(relay)}>
        {r => (
          <div class="max-w-4xl space-y-6">
            <RelayDetailCard
              relay={r()}
              currentMembers={members()?.length}
              showTenant
              editHref={`/relays/${params.id}/edit`}
              moderationHref={`/moderation?relay=${params.id}`}
              busy={busy()}
              onDeactivate={refreshing(deactivate)}
              onReactivate={refreshing(reactivate)}
              onErase={refreshing(async () => {
                await erase()
                void refetchMembers()
              })}
              onPurge={refreshing(purge)}
              onToggle={toggle}
              enforcePlanLimits={false}
              showPlanActions={false}
              mutateRelay={actions.mutate}
            />
            <section aria-label="Moderation whitelist" class="flex items-center justify-between gap-4 rounded-xl border border-zinc-200 bg-white px-4 py-3.5">
              <div>
                <h2 class="text-sm font-semibold text-zinc-900">Moderation whitelist</h2>
                <p class="mt-0.5 text-[13px] text-zinc-600">A whitelisted relay's items skip Unmoderated and the To moderate count, but still show in All.</p>
              </div>
              <Toggle relayId={r().id} />
            </section>
            <ActivityFeed activity={loaded(activity) ?? []} loading={activity.loading} error={activity.error} />
          </div>
        )}
      </Show>
    </Page>
  )
}

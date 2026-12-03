import { createSignal, For, Show, type JSX } from "solid-js"
import { getPayoutStatus, type PayoutStatus, type Tenant } from "@/shared/lib/api"
import { formatError, formatLongDate } from "@/shared/lib/format"
import { setToastMessage } from "@/shared/lib/state"

const ordinal = new Intl.PluralRules("en-US", { type: "ordinal" })
const SUFFIXES: Record<string, string> = { one: "st", two: "nd", few: "rd", other: "th" }

// The day of the month a billing anchor falls on, as "the 1st of each month".
function billingDay(anchor: number) {
  const day = new Date(anchor * 1000).getDate()
  return `The ${day}${SUFFIXES[ordinal.select(day)]} of each month`
}

// A tenant's billing set-up: when they joined and are billed, how they pay, and whether they can be paid.
export default function Facts(props: { tenant: Tenant; onPayoutsChecked: () => void }) {
  const [payouts, setPayouts] = createSignal<PayoutStatus>()
  const [checking, setChecking] = createSignal(false)

  async function checkPayouts() {
    setChecking(true)
    try {
      setPayouts(await getPayoutStatus(props.tenant.pubkey))
      props.onPayoutsChecked()
    } catch (e) {
      setToastMessage(formatError(e, "Couldn't check payouts with Stripe"))
    } finally {
      setChecking(false)
    }
  }

  const facts = (): { label: string; value: JSX.Element; quiet?: boolean }[] => [
    { label: "Tenant since", value: formatLongDate(props.tenant.created_at) },
    { label: "Billing period starts", value: props.tenant.billing_anchor ? billingDay(props.tenant.billing_anchor) : "Not billed yet", quiet: !props.tenant.billing_anchor },
    {
      label: "Card on file",
      value: props.tenant.stripe_payment_method_id ? (props.tenant.stripe_error ? <span class="text-red-700">Saved, last charge failed</span> : "Saved") : "Not saved",
      quiet: !props.tenant.stripe_payment_method_id,
    },
    {
      label: "Lightning wallet (NWC)",
      value: props.tenant.nwc_is_set ? (props.tenant.nwc_error ? <span class="text-red-700">Connected, last payment failed</span> : "Connected") : "Not set",
      quiet: !props.tenant.nwc_is_set,
    },
    { label: "Stripe customer", value: <span class="font-mono text-[13px]">{props.tenant.stripe_customer_id || "None"}</span>, quiet: !props.tenant.stripe_customer_id },
    {
      label: "Member payouts",
      value: (
        <span class="flex flex-wrap items-baseline gap-x-2">
          <Show when={payouts()} fallback={<span>{props.tenant.payouts_ready ? "Ready" : "Not ready"}, as of last check</span>}>
            {status => <span>{status().ready ? "Ready" : status().account_id ? `Not ready${status().reason ? `: ${status().reason}` : ""}` : "Not set up"}</span>}
          </Show>
          <button type="button" onClick={checkPayouts} disabled={checking()} class="text-[13px] font-medium text-blue-800 hover:underline disabled:opacity-50">
            {checking() ? "Checking…" : "Check with Stripe"}
          </button>
        </span>
      ),
      quiet: !props.tenant.payouts_ready && !payouts()?.ready,
    },
  ]

  return (
    <section aria-label="Billing facts" class="rounded-[14px] border border-zinc-200 bg-white px-5 py-4">
      <dl class="grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-x-6 gap-y-3.5">
        <For each={facts()}>
          {fact => (
            <div class="min-w-0">
              <dt class="text-xs font-medium text-zinc-500">{fact.label}</dt>
              <dd class={`mt-0.5 text-sm ${fact.quiet ? "text-zinc-500" : "text-zinc-900"}`}>{fact.value}</dd>
            </div>
          )}
        </For>
      </dl>
    </section>
  )
}

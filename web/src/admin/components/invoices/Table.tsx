import { A } from "@solidjs/router"
import { For, Show } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { invoiceStatus, type Invoice } from "@/shared/lib/api"
import { formatUsd } from "@/shared/lib/format"
import { methodLabel } from "@/shared/lib/paymentMethod"
import Name from "@/admin/components/tenants/Name"
import { shortPeriod } from "@/admin/lib/time"

const STATUS_STYLES = {
  paid: "bg-green-50 text-green-700",
  open: "bg-yellow-50 text-yellow-700",
  void: "bg-zinc-100 text-zinc-600",
} as const

// Invoices as rows linking to each, with their tenant when `profiles` is given.
export default function Table(props: { invoices: Invoice[]; profiles?: Record<string, ProfileContent | undefined>; empty: string }) {
  const grid = () => ({
    "grid-template-columns": props.profiles
      ? "minmax(110px, 1.4fr) minmax(110px, 1.2fr) 72px 68px 56px"
      : "minmax(120px, 1.6fr) minmax(72px, 1fr) 68px 56px",
  })

  return (
    <div class="overflow-x-auto">
      <div class={props.profiles ? "min-w-[470px]" : "min-w-[360px]"}>
        <div class="grid gap-3 border-b border-zinc-100 px-1.5 py-2.5 text-xs font-medium text-zinc-600" style={grid()}>
          <Show when={props.profiles}>
            <span>Tenant</span>
          </Show>
          <span>Period</span>
          <span>Paid with</span>
          <span class="text-right">Amount</span>
          <span class="text-right">Status</span>
        </div>
        <Show when={props.invoices.length > 0} fallback={<p class="px-2 py-8 text-center text-sm text-zinc-500">{props.empty}</p>}>
          <For each={props.invoices}>
            {invoice => (
              <A
                href={`/invoices/${invoice.id}`}
                class="grid items-center gap-3 rounded-lg border-b border-zinc-100 px-1.5 py-2.5 text-[13px] text-zinc-900 hover:bg-zinc-50 hover:no-underline"
                style={grid()}
              >
                <Show when={props.profiles}>
                  {profiles => <Name pubkey={invoice.tenant_pubkey} profile={profiles()[invoice.tenant_pubkey]} class="block truncate font-medium" />}
                </Show>
                <span class="truncate text-zinc-600">{shortPeriod(invoice.period_start, invoice.period_end)}</span>
                <span class="truncate text-zinc-600">{invoice.method ? methodLabel(invoice.method) : "—"}</span>
                <span class="text-right tabular-nums">{formatUsd(invoice.amount)}</span>
                <span class={`justify-self-end rounded-full px-2 py-0.5 text-[11.5px] font-semibold capitalize ${STATUS_STYLES[invoiceStatus(invoice)]}`}>
                  {invoiceStatus(invoice)}
                </span>
              </A>
            )}
          </For>
        </Show>
      </div>
    </div>
  )
}

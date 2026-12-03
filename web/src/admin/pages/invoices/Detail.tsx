import { useParams } from "@solidjs/router"
import { createResource, Show } from "solid-js"
import BackLink from "@/shared/components/BackLink"
import InvoiceItemsList from "@/shared/components/payment/InvoiceItemsList"
import ResourceState from "@/shared/components/ResourceState"
import { getInvoice, listInvoiceItems } from "@/shared/lib/api"
import { loaded } from "@/shared/lib/resource"
import useMinLoading from "@/shared/lib/useMinLoading"
import Summary from "@/admin/components/invoices/Summary"
import Page from "@/admin/components/Page"

export default function Detail() {
  const params = useParams()
  const invoiceId = () => params.id ?? ""
  const [invoice] = createResource(invoiceId, getInvoice)
  const [items] = createResource(invoiceId, async id => {
    if (!id) return []

    try {
      return await listInvoiceItems(id)
    } catch {
      return []
    }
  })
  const loading = useMinLoading(() => invoice.loading && !invoice())

  return (
    <Page title="Invoice" subtitle={<span class="font-mono text-xs">{invoiceId()}</span>} before={<BackLink label="Back" />}>
      <ResourceState loading={loading()} error={invoice.error} loadingText="Loading invoice..." errorText="Failed to load invoice." />
      <Show when={!loading() && loaded(invoice)}>
        {i => (
          <div class="max-w-4xl space-y-6">
            <Summary invoice={i()} />
            <Show when={(items()?.length ?? 0) > 0}>
              <InvoiceItemsList items={items() ?? []} />
            </Show>
          </div>
        )}
      </Show>
    </Page>
  )
}

import { createEffect, createResource, createSignal, Match, Show, Switch } from "solid-js"
import QRCode from "qrcode"
import Modal from "@/shared/components/Modal"
import ModalHeader from "@/shared/components/ModalHeader"
import PaymentSetup from "@/shared/components/PaymentSetup"
import SegmentedTabs from "@/shared/components/SegmentedTabs"
import InvoiceItemsList from "@/shared/components/payment/InvoiceItemsList"
import LightningPayBody, { type Lightning } from "@/shared/components/payment/LightningPayBody"
import { billingTenant, setToastMessage } from "@/shared/lib/state"
import { copyToClipboard } from "@/shared/lib/clipboard"
import { useRedirect } from "@/shared/lib/useRedirect"
import { createInvoiceCheckout, ensureInvoiceBolt11, getInvoice, invoiceStatus, listInvoiceItems, reconcileInvoice, type Invoice, type InvoiceStatus } from "@/shared/lib/api"
import { autopayConfigured } from "@/shared/lib/paymentMethod"
import { formatError, formatPeriod, formatUsd } from "@/shared/lib/format"
import { loaded } from "@/shared/lib/resource"

type PayStatus = "idle" | "loading" | "success" | "error"
type PayMethod = "lightning" | "card"

type PaymentInvoice = Pick<Invoice, "id" | "amount" | "paid_at" | "voided_at"> &
  Partial<Pick<Invoice, "period_start" | "period_end">>

type PaymentDialogProps = {
  invoice: PaymentInvoice
  open: boolean
  onClose: () => void
  // Off when the caller asks for automatic payments itself once the dialog closes.
  offerSetup?: boolean
}

export default function PaymentDialog(props: PaymentDialogProps) {
  const [lightning, setLightning] = createSignal<Lightning>({ status: "loading" })
  const [payStatus, setPayStatus] = createSignal<PayStatus>("idle")
  const [payMethod, setPayMethod] = createSignal<PayMethod>("lightning")
  const [showPaymentSetup, setShowPaymentSetup] = createSignal(false)
  const [setupSaved, setSetupSaved] = createSignal(false)
  // A paid or void invoice can't be paid, so the dialog says which it is instead.
  const [status, setStatus] = createSignal<InvoiceStatus>("open")
  const [items] = createResource(
    () => (props.open ? props.invoice.id : undefined),
    listInvoiceItems,
  )

  // Stripe Checkout can clear a 3D Secure challenge that charging a saved card can't.
  const checkout = useRedirect()

  const hasAutopay = () => {
    const t = billingTenant()
    return t ? autopayConfigured(t) : false
  }

  async function loadBolt11() {
    if (!props.invoice.id) return
    setLightning({ status: "loading" })

    try {
      const { lnbc, settled_at } = await ensureInvoiceBolt11(props.invoice.id)
      if (settled_at != null) {
        setStatus("paid")
        return
      }
      setLightning({ status: "ready", lnbc, qr: await QRCode.toDataURL(lnbc, { width: 256, margin: 2 }) })
    } catch (e) {
      // The API refuses a Lightning invoice for an invoice that closed after the dialog's copy was read.
      const current = await getInvoice(props.invoice.id).catch(() => undefined)
      if (current && invoiceStatus(current) !== "open") {
        setStatus(invoiceStatus(current))
        return
      }
      setLightning({ status: "error", message: formatError(e, "Failed to generate Lightning invoice") })
    }
  }

  createEffect(() => {
    if (!props.open || !props.invoice.id) return
    const known = invoiceStatus(props.invoice)
    setStatus(known)
    if (known === "open") void loadBolt11()
  })

  createEffect(() => {
    const err = checkout.error()
    if (err) setToastMessage(err)
  })

  async function checkPayment() {
    setPayStatus("loading")
    try {
      const invoice = await reconcileInvoice(props.invoice.id)
      if (invoice.paid_at != null) {
        setPayStatus("success")
      } else if (invoice.voided_at != null) {
        setPayStatus("idle")
        setStatus("void")
      } else {
        setPayStatus("error")
        setToastMessage("Payment not yet confirmed. Please try again after sending.")
      }
    } catch (e) {
      setPayStatus("error")
      setToastMessage(formatError(e, "Failed to check payment status"))
    }
  }

  function handleClose() {
    setPayStatus("idle")
    setLightning({ status: "loading" })
    setPayMethod("lightning")
    checkout.reset()
    props.onClose()
  }

  const amountLabel = () => formatUsd(props.invoice.amount)

  const periodLabel = () => formatPeriod(props.invoice.period_start, props.invoice.period_end)

  return (
    <>
    <Modal open={props.open} onClose={handleClose}>
      <ModalHeader title={status() === "open" ? "Pay Invoice" : "Invoice"} onClose={handleClose}>
        <p class="text-2xl font-bold text-gray-900 mt-1">{amountLabel()}</p>
        <Show when={periodLabel()}>
          <p class="text-xs text-gray-500 mt-0.5">Billing period {periodLabel()}</p>
        </Show>
      </ModalHeader>

      <div class="px-6 py-4 min-h-[240px] flex flex-col items-center justify-center">
        <Switch
          fallback={
            <div class="w-full space-y-4">
              <Show when={(loaded(items) ?? []).length > 0}>
                <InvoiceItemsList items={loaded(items) ?? []} />
              </Show>

              <SegmentedTabs
                tabs={[{ value: "lightning", label: "Lightning" }, { value: "card", label: "Card" }]}
                selected={payMethod()}
                onSelect={setPayMethod}
              />

              <Show when={payMethod() === "lightning"}>
                <LightningPayBody
                  lightning={lightning()}
                  onRetry={() => void loadBolt11()}
                  onCopy={(lnbc) => void copyToClipboard(lnbc, { successMessage: "Invoice copied" })}
                />
              </Show>

              <Show when={payMethod() === "card"}>
                <div class="text-center space-y-4">
                  <div class="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-gray-100">
                    <svg class="w-6 h-6 text-gray-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                      <rect x="1" y="4" width="22" height="16" rx="2" ry="2" />
                      <line x1="1" y1="10" x2="23" y2="10" />
                    </svg>
                  </div>
                  <p class="text-sm text-gray-600">
                    Pay this invoice on Stripe's secure checkout. You'll be redirected and brought back here once it's done.
                  </p>
                  <button
                    type="button"
                    onClick={() => void checkout.go(() => createInvoiceCheckout(props.invoice.id, window.location.href), "Failed to open checkout")}
                    disabled={checkout.redirecting()}
                    class="w-full py-2 px-4 bg-blue-600 text-white text-sm font-medium rounded-lg hover:bg-blue-700 disabled:opacity-50 transition-colors"
                  >
                    {checkout.redirecting() ? "Redirecting..." : `Pay ${amountLabel()} by card`}
                  </button>
                </div>
              </Show>
            </div>
          }
        >
          <Match when={payStatus() === "success"}>
            <div class="text-center space-y-3">
              <div class="mx-auto mb-3 flex h-12 w-12 items-center justify-center rounded-full bg-green-100">
                <svg class="w-6 h-6 text-green-600" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <polyline points="20 6 9 17 4 12" />
                </svg>
              </div>
              <p class="text-sm font-medium text-gray-900">Payment confirmed!</p>
              <p class="text-xs text-gray-500">Thank you. Your payment was received.</p>
              <Show when={(props.offerSetup ?? true) && !hasAutopay()}>
                <button
                  type="button"
                  onClick={() => setShowPaymentSetup(true)}
                  class="mt-2 inline-flex items-center justify-center rounded-lg border border-blue-200 bg-blue-50 px-4 py-2 text-sm font-medium text-blue-700 hover:bg-blue-100 transition-colors"
                >
                  Set up automatic payments
                </button>
              </Show>
            </div>
          </Match>
          <Match when={status() !== "open"}>
            <div class="text-center space-y-1">
              <p class="text-sm font-medium text-gray-900">
                {status() === "paid" ? "This invoice is paid." : "This invoice is void."}
              </p>
              <p class="text-xs text-gray-500">
                {status() === "paid" ? "Nothing more is owed on it." : "It was cancelled, so nothing is owed on it."}
              </p>
            </div>
          </Match>
        </Switch>
      </div>

      <div class="px-6 py-4 flex justify-between gap-3 border-t border-gray-100">
        <Show
          when={payStatus() !== "success" && status() === "open"}
          fallback={
            <div class="flex justify-end w-full">
              <button
                type="button"
                onClick={handleClose}
                class="py-2 px-4 bg-blue-600 text-white text-sm font-medium rounded-lg hover:bg-blue-700"
              >
                Done
              </button>
            </div>
          }
        >
          <button
            type="button"
            onClick={handleClose}
            class="py-2 px-4 border border-gray-300 text-gray-700 text-sm rounded-lg hover:bg-gray-50 transition-colors"
          >
            Pay Later
          </button>
          <Show when={payMethod() === "lightning"}>
            <button
              type="button"
              onClick={checkPayment}
              disabled={payStatus() === "loading" || lightning().status !== "ready"}
              class="py-2 px-4 bg-blue-600 text-white text-sm font-medium rounded-lg hover:bg-blue-700 disabled:opacity-50 transition-colors"
            >
              {payStatus() === "loading" ? "Checking..." : "Complete Payment"}
            </button>
          </Show>
        </Show>
      </div>
    </Modal>
    <PaymentSetup
      open={showPaymentSetup()}
      onClose={() => {
        setShowPaymentSetup(false)
        if (setupSaved()) {
          setSetupSaved(false)
          props.onClose()
        }
      }}
      onSaved={() => setSetupSaved(true)}
    />
    </>
  )
}

import { createEffect, createSignal, onCleanup, Show } from "solid-js"
import { first } from "@welshman/lib"
import PaymentDialog from "@/shared/components/PaymentDialog"
import PaymentSetup from "@/shared/components/PaymentSetup"
import { account } from "@/shared/lib/account"
import { invoiceStatus, listPayableInvoices, listTenantInvoices, reconcileTenant, type Invoice } from "@/shared/lib/api"
import { formatError } from "@/shared/lib/format"
import { autopayConfigured } from "@/shared/lib/paymentMethod"
import { refetchBilling, setBillingFlowActive, setToastMessage } from "@/shared/lib/state"

type Step =
  | { kind: "idle" }
  | { kind: "reconciling" }
  | { kind: "pay"; invoice: Invoice }
  | { kind: "setup" }

// After a paid plan is picked, a tenant without automatic payments pays what's open, oldest first, then sets them up, while the banner stays quiet.
export function usePostPaidFlow() {
  const [step, setStep] = createSignal<Step>({ kind: "idle" })

  createEffect(() => setBillingFlowActive(step().kind !== "idle"))
  onCleanup(() => setBillingFlowActive(false))

  // Whether the tenant is now being prompted, rather than paying automatically.
  async function start(): Promise<boolean> {
    setStep({ kind: "reconciling" })
    try {
      const pubkey = account()!.pubkey
      const tenant = await reconcileTenant(pubkey)
      if (autopayConfigured(tenant)) {
        setStep({ kind: "idle" })
        return false
      }

      const invoice = first(listPayableInvoices(await listTenantInvoices(pubkey)))
      setStep(invoice ? { kind: "pay", invoice } : { kind: "setup" })
      return true
    } catch (e) {
      setStep({ kind: "idle" })
      throw e
    }
  }

  // Prompt for the next payable invoice once `shown` is paid, else go on to setup, so one left unpaid is never shown again.
  async function advance(shown: Invoice) {
    setStep({ kind: "reconciling" })
    try {
      const pubkey = account()!.pubkey
      await reconcileTenant(pubkey)
      const invoices = await listTenantInvoices(pubkey)
      const isShownPaid = invoices.some(inv => inv.id === shown.id && invoiceStatus(inv) === "paid")
      const invoice = isShownPaid ? first(listPayableInvoices(invoices)) : undefined
      setStep(invoice ? { kind: "pay", invoice } : { kind: "setup" })
    } catch (e) {
      setToastMessage(formatError(e, "Failed to update billing"))
      setStep({ kind: "setup" })
    } finally {
      refetchBilling()
    }
  }

  return { step, setStep, start, advance }
}

type PostPaidFlow = ReturnType<typeof usePostPaidFlow>

export default function PostPaidPrompts(props: { flow: PostPaidFlow; onDone?: () => void }) {
  const invoice = () => {
    const step = props.flow.step()
    return step.kind === "pay" ? step.invoice : undefined
  }

  return (
    <>
      <Show when={invoice()}>
        {(inv) => (
          <PaymentDialog
            invoice={inv()}
            open={true}
            offerSetup={false}
            onClose={() => void props.flow.advance(inv())}
          />
        )}
      </Show>
      <PaymentSetup
        open={props.flow.step().kind === "setup"}
        onClose={() => {
          props.flow.setStep({ kind: "idle" })
          refetchBilling()
          props.onDone?.()
        }}
      />
    </>
  )
}

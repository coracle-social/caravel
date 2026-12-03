import type { Plan as PlanType } from "@/shared/lib/api"
import { FREE } from "@/shared/lib/plans"
import { planName } from "@/admin/lib/relays"

// A relay's plan as a small label, tinted by whether it is paid.
export default function Plan(props: { planId: string; plans: PlanType[] }) {
  return (
    <span class={`shrink-0 rounded-[5px] px-1.5 py-px text-[11px] font-semibold ${props.planId === FREE ? "bg-zinc-100 text-zinc-700" : "bg-blue-50 text-blue-800"}`}>
      {planName(props.planId, props.plans)}
    </span>
  )
}

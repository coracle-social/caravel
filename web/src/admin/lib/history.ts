import { formatUsd } from "@/shared/lib/format"
import { methodLabel } from "@/shared/lib/paymentMethod"
import { relayName, type Activity, type ActivityType, type Invoice, type Plan, type Relay, type Tenant } from "@/shared/lib/api"
import { planName } from "@/admin/lib/relays"
import { shortPeriod } from "@/admin/lib/time"

export type HistoryTone = "neutral" | "good" | "bad"

// One thing that happened to a tenant, their relays or their invoices.
export type HistoryEntry = {
  at: number
  what: string
  detail: string
  tone: HistoryTone
}

const ACTIVITY: Record<ActivityType, { what: string; tone: HistoryTone }> = {
  create_relay: { what: "Created relay", tone: "good" },
  update_relay: { what: "Updated relay", tone: "neutral" },
  activate_relay: { what: "Reactivated relay", tone: "good" },
  deactivate_relay: { what: "Paused relay", tone: "neutral" },
  purge_relay: { what: "Deleted relay", tone: "bad" },
  mark_relay_delinquent: { what: "Relay marked delinquent", tone: "bad" },
  unmark_relay_delinquent: { what: "Relay restored after payment", tone: "good" },
}

export const activityLabel = (activity: Activity) => ACTIVITY[activity.activity_type].what

export const activityTone = (activity: Activity) => ACTIVITY[activity.activity_type].tone

// An activity in words, naming the relay and the plan it was on. A plan change
// shows the plan before when `previous`, the relay's activity before it, is known.
export function describeActivity(activity: Activity, relay: Relay | undefined, plans: Plan[], previous?: Activity): HistoryEntry {
  const name = relay ? relayName(relay) : activity.relay_id
  const plan = planName(activity.snapshot.plan_id, plans)
  const planChanged = activity.activity_type === "update_relay" && previous && previous.snapshot.plan_id !== activity.snapshot.plan_id
  return {
    at: activity.created_at,
    what: planChanged ? "Changed plan" : activityLabel(activity),
    detail: planChanged ? `${name}, ${planName(previous.snapshot.plan_id, plans)} to ${plan}` : `${name} on ${plan}`,
    tone: activityTone(activity),
  }
}

// A tenant's history, newest first: becoming a tenant, their relays' activity,
// their invoices being cut, paid and voided, and being marked delinquent or banned.
export function tenantHistory(tenant: Tenant, relays: Relay[], activity: Activity[], invoices: Invoice[], plans: Plan[]): HistoryEntry[] {
  const relaysById = new Map(relays.map(relay => [relay.id, relay]))
  const ordered = [...activity].sort((a, b) => a.created_at - b.created_at)
  const entries: HistoryEntry[] = ordered.map((item, i) => {
    const previous = ordered.slice(0, i).reverse().find(earlier => earlier.relay_id === item.relay_id)
    return describeActivity(item, relaysById.get(item.relay_id), plans, previous)
  })

  for (const invoice of invoices) {
    const period = shortPeriod(invoice.period_start, invoice.period_end)
    entries.push({ at: invoice.created_at, what: "Invoiced", detail: `${formatUsd(invoice.amount)} for ${period}`, tone: "neutral" })
    if (invoice.paid_at != null) {
      const method = invoice.method ? ` by ${methodLabel(invoice.method).toLowerCase()}` : ""
      entries.push({ at: invoice.paid_at, what: "Paid", detail: `${formatUsd(invoice.amount)}${method}`, tone: "good" })
    }
    if (invoice.voided_at != null) {
      entries.push({ at: invoice.voided_at, what: "Voided invoice", detail: `${formatUsd(invoice.amount)} for ${period}`, tone: "neutral" })
    }
  }

  entries.push({ at: tenant.created_at, what: "Became a tenant", detail: "", tone: "neutral" })
  if (tenant.churned_at != null) entries.push({ at: tenant.churned_at, what: "Marked delinquent", detail: "Relays paused until paid", tone: "bad" })
  if (tenant.banned_at != null) entries.push({ at: tenant.banned_at, what: "Banned", detail: "", tone: "bad" })

  return entries.sort((a, b) => b.at - a.at)
}

import type { Confirmation } from "@/shared/components/ConfirmDialog"
import { formatUsd } from "@/shared/lib/format"

// What an admin can do to a tenant from their page.
export type TenantAction = "charge" | "revoke" | "delete" | "ban" | "unban"

// What confirming each action asks, for a tenant called `label` who owes `owed` on `count` invoices.
export function confirmation(action: TenantAction, label: string, owed: number, count: number): Confirmation {
  switch (action) {
    case "charge":
      return {
        title: "Charge the tenant now?",
        description: `${label} will be charged ${formatUsd(owed)} on ${count} open ${count === 1 ? "invoice" : "invoices"}, oldest first.`,
        details: [
          "Their billing is brought up to date first, and their saved card is synced with Stripe.",
          "Each open invoice is charged to their Lightning wallet first, then to their card if the wallet refuses or isn't connected, stopping at the first that can't be paid.",
          "If the wallet doesn't answer, the card waits until that Lightning invoice expires unpaid, up to an hour, then is charged before the wallet is asked again.",
          "If a card charge's outcome is unknown, it's retried before the wallet is asked, and nothing else is charged until it's settled.",
          "Once they're all paid, charges that waited on the draft are billed and charged too.",
          "A failed charge is recorded on the tenant, as it would be by the hourly billing run.",
        ],
        confirmLabel: "Yes, charge now",
        busyLabel: "Charging...",
        tone: "primary",
      }
    case "revoke":
      return {
        title: "Revoke sessions?",
        description: `${label} will be signed out of every browser now.`,
        details: ["They can sign in again with their key: this doesn't ban them.", "Their relays keep running."],
        confirmLabel: "Yes, sign them out",
        busyLabel: "Revoking...",
        tone: "danger",
      }
    case "delete":
      return {
        title: "Delete tenant?",
        description: `${label}'s relays will be deleted and their billing settled.`,
        details: [
          "All of the tenant's relays will be permanently deleted — data and config — and their subdomains freed.",
          "Billing is canceled: open invoices are voided and outstanding charges forgiven.",
          "The tenant is not banned, and can sign in and create relays again.",
          "Deleted relays and forgiven invoices are not restored.",
        ],
        confirmLabel: "Yes, delete tenant",
        busyLabel: "Deleting...",
        tone: "danger",
      }
    case "ban":
      return {
        title: "Ban tenant?",
        description: `${label} will be banned immediately.`,
        details: [
          "All of the tenant's relays will be permanently deleted — data and config.",
          "Billing is canceled: open invoices are voided and outstanding charges forgiven.",
          "The tenant can no longer create relays.",
          "Lifting the ban later does not restore deleted relays.",
        ],
        confirmLabel: "Yes, ban tenant",
        busyLabel: "Banning...",
        tone: "danger",
      }
    case "unban":
      return {
        title: "Unban tenant?",
        description: `${label} will be able to use the service again.`,
        details: ["The tenant can create relays again, and billing resumes on new activity.", "Deleted relays and forgiven invoices are not restored."],
        confirmLabel: "Yes, unban tenant",
        busyLabel: "Unbanning...",
        tone: "primary",
      }
  }
}

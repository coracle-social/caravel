import type { NostrEvent } from "@/shared/lib/api"
import { tagValue } from "@/shared/lib/tags"

// What a report says is wrong: the type its first tag gives, or else nothing.
export const reportReason = (report: NostrEvent) => tagValue(report, "e", 2) || tagValue(report, "p", 2) || ""

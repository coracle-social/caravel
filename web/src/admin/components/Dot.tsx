import type { HistoryTone } from "@/admin/lib/history"

const TONES: Record<HistoryTone, string> = {
  neutral: "bg-zinc-400",
  good: "bg-green-600",
  bad: "bg-red-600",
}

// A small dot colored by whether what it marks was good, bad or neither.
export default function Dot(props: { tone: HistoryTone; class?: string }) {
  return <span class={`h-2 w-2 shrink-0 rounded-full ${TONES[props.tone]} ${props.class ?? ""}`} />
}

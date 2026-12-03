import { A } from "@solidjs/router"
import { Show, type JSX } from "solid-js"
import Sparkline from "@/admin/components/Sparkline"

export type TileTone = "neutral" | "good" | "warning"

const NOTE_TONES: Record<TileTone, string> = {
  neutral: "text-zinc-600",
  good: "font-medium text-green-700",
  warning: "font-semibold text-amber-700",
}

// A headline figure linking to where it comes from, with a note and an optional trend.
export default function Tile(props: { label: string; value: JSX.Element; note?: JSX.Element; tone?: TileTone; spark?: number[]; sparkClass?: string; href: string }) {
  return (
    <A href={props.href} class="flex flex-col gap-1.5 rounded-xl border border-zinc-200 bg-white px-4 pb-3.5 pt-4 text-zinc-900 hover:border-zinc-400 hover:no-underline">
      <span class="text-[13px] font-medium text-zinc-600">{props.label}</span>
      <span class="flex items-end justify-between gap-2">
        <span class="text-[30px] font-bold leading-tight tracking-tight tabular-nums">{props.value}</span>
        <Show when={props.spark}>{spark => <Sparkline values={spark()} class={props.sparkClass ?? "text-zinc-700"} />}</Show>
      </span>
      <span class={`text-[12.5px] ${NOTE_TONES[props.tone ?? "neutral"]}`}>{props.note}</span>
    </A>
  )
}

import { For } from "solid-js"

export type BreakdownPart = { label: string; count: number; class: string }

// How a whole splits into parts, as one bar of segments with a legend under it.
export default function Breakdown(props: { parts: BreakdownPart[] }) {
  const shown = () => props.parts.filter(part => part.count > 0)

  return (
    <div>
      <div class="mt-3.5 flex h-2.5 gap-0.5 overflow-hidden rounded" aria-hidden="true">
        <For each={shown()}>{part => <div class={part.class} style={{ flex: part.count }} />}</For>
      </div>
      <ul class="mt-2.5 flex flex-wrap gap-x-[18px] gap-y-1.5 text-[12.5px] text-zinc-700">
        <For each={props.parts}>
          {part => (
            <li class="flex items-center gap-1.5">
              <span class={`h-2.5 w-2.5 rounded-[3px] ${part.class}`} />
              {part.label} <b class="font-semibold tabular-nums">{part.count.toLocaleString()}</b>
            </li>
          )}
        </For>
      </ul>
    </div>
  )
}

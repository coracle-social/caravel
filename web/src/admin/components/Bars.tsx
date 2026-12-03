import { For } from "solid-js"

// Counts as a row of thin bars scaled to the largest, which narrow as there are more of them.
export default function Bars(props: { values: number[]; class?: string; label?: string }) {
  const max = () => Math.max(0, ...props.values)
  const width = () => (props.values.length > 14 ? 2 : 5)

  return (
    <span class="flex h-[22px] items-end gap-px" role="img" aria-label={props.label}>
      <For each={props.values}>
        {value => (
          <span
            class={`rounded-t-[1px] ${value > 0 ? props.class ?? "bg-zinc-400" : "bg-zinc-200"}`}
            style={{ width: `${width()}px`, height: `${max() === 0 || value === 0 ? 2 : Math.max(2, Math.round((value / max()) * 22))}px` }}
          />
        )}
      </For>
    </span>
  )
}

import { For } from "solid-js"

// A row of filters, the selected one filled.
export default function Pills<T extends string>(props: { label: string; options: { value: T; label: string; count?: number }[]; selected: T; onSelect: (value: T) => void }) {
  return (
    <div role="group" aria-label={props.label} class="flex flex-wrap gap-1.5">
      <For each={props.options}>
        {option => (
          <button
            type="button"
            aria-pressed={option.value === props.selected}
            onClick={() => props.onSelect(option.value)}
            class={`rounded-full border px-3 py-1.5 text-[13px] ${option.value === props.selected ? "border-zinc-900 bg-zinc-900 font-medium text-white" : "border-zinc-300 bg-white text-zinc-700 hover:border-zinc-400"}`}
          >
            {option.label}
            {option.count === undefined ? "" : <span class={option.value === props.selected ? "text-zinc-300" : "text-zinc-500"}> {option.count.toLocaleString()}</span>}
          </button>
        )}
      </For>
    </div>
  )
}

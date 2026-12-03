import { For } from "solid-js"

// A choice between a few options, as a segmented control.
export default function Switch<T>(props: { label: string; options: readonly T[]; selected: T; optionLabel: (option: T) => string; onSelect: (option: T) => void }) {
  return (
    <div role="group" aria-label={props.label} class="flex gap-0.5 rounded-[10px] bg-zinc-200 p-[3px]">
      <For each={props.options}>
        {option => (
          <button
            type="button"
            aria-pressed={option === props.selected}
            onClick={() => props.onSelect(option)}
            class={`min-h-[34px] rounded-lg px-3 text-[13px] ${option === props.selected ? "bg-white font-semibold text-zinc-900 shadow-sm" : "text-zinc-700 hover:text-zinc-900"}`}
          >
            {props.optionLabel(option)}
          </button>
        )}
      </For>
    </div>
  )
}

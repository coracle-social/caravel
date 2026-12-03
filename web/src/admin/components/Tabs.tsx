import { For } from "solid-js"

// A row of tabs underlined when selected, each with a count.
export default function Tabs<T extends string>(props: { label: string; tabs: { value: T; label: string; count?: number }[]; selected: T; onSelect: (value: T) => void }) {
  return (
    <div role="tablist" aria-label={props.label} class="flex gap-1 overflow-x-auto border-b border-zinc-200">
      <For each={props.tabs}>
        {tab => (
          <button
            type="button"
            role="tab"
            aria-selected={tab.value === props.selected}
            onClick={() => props.onSelect(tab.value)}
            class={`min-h-10 shrink-0 px-3 py-2.5 text-[13.5px] ${tab.value === props.selected ? "font-semibold text-zinc-900 shadow-[inset_0_-2px_0_#18181b]" : "text-zinc-600 hover:text-zinc-900"}`}
          >
            {tab.label}
            {tab.count === undefined ? "" : ` · ${tab.count.toLocaleString()}`}
          </button>
        )}
      </For>
    </div>
  )
}

import { For } from "solid-js"

// A labelled dropdown whose empty option means no choice.
export default function Select(props: { label: string; value: string; anyLabel?: string; options: readonly { value: string; label: string }[]; onChange: (value: string) => void }) {
  return (
    <label class="flex items-center gap-2 text-[13px] text-zinc-600">
      {props.label}
      <select
        value={props.value}
        onChange={event => props.onChange(event.currentTarget.value)}
        class="h-9 rounded-lg border border-zinc-300 bg-white px-2.5 text-[13px] text-zinc-900 focus:outline-none focus:ring-2 focus:ring-blue-500"
      >
        {props.anyLabel !== undefined && <option value="">{props.anyLabel}</option>}
        <For each={props.options}>{option => <option value={option.value}>{option.label}</option>}</For>
      </select>
    </label>
  )
}

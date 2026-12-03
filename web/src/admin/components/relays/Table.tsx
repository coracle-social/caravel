import { A } from "@solidjs/router"
import { For, Show, type JSX } from "solid-js"
import type { RelayRow } from "@/admin/lib/relays"

// One column of a relay table: its heading, its width in the grid, and its cells.
export type Column = {
  label: string
  width: string
  align?: "right"
  cell: (row: RelayRow) => JSX.Element
}

// Relays as rows linking to each relay, in the columns a page picks.
export default function Table(props: { rows: RelayRow[]; columns: Column[]; minWidth: number; empty: string }) {
  const grid = () => ({ "grid-template-columns": props.columns.map(column => column.width).join(" ") })
  const align = (column: Column) => (column.align === "right" ? "text-right justify-self-end" : "")

  return (
    <div class="overflow-x-auto">
      <div style={{ "min-width": `${props.minWidth}px` }}>
        <div class="grid gap-3 border-b border-zinc-100 px-2 py-2.5 text-xs font-medium text-zinc-600" style={grid()}>
          <For each={props.columns}>{column => <span class={align(column)}>{column.label}</span>}</For>
        </div>
        <Show when={props.rows.length > 0} fallback={<p class="px-2 py-8 text-center text-sm text-zinc-500">{props.empty}</p>}>
          <For each={props.rows}>
            {row => (
              <A
                href={`/relays/${row.relay.id}`}
                class="grid items-center gap-3 rounded-lg border-b border-zinc-100 px-2 py-2.5 text-zinc-900 hover:bg-zinc-50 hover:no-underline"
                style={grid()}
              >
                <For each={props.columns}>{column => <span class={`min-w-0 ${align(column)}`}>{column.cell(row)}</span>}</For>
              </A>
            )}
          </For>
        </Show>
      </div>
    </div>
  )
}

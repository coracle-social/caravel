import { Show } from "solid-js"

// Which rows of how many a page shows, and buttons to the pages either side.
export default function Pager(props: { page: number; pageSize: number; total: number; onPage: (page: number) => void }) {
  const pages = () => Math.max(1, Math.ceil(props.total / props.pageSize))
  const first = () => Math.min(props.total, props.page * props.pageSize + 1)
  const last = () => Math.min(props.total, (props.page + 1) * props.pageSize)
  const button = "rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-[13px] text-zinc-700 hover:bg-zinc-50 disabled:cursor-not-allowed disabled:opacity-40"

  return (
    <Show when={props.total > 0}>
      <div class="flex items-center justify-between gap-3 px-2 pt-3 text-[13px] text-zinc-600">
        <span>
          {first().toLocaleString()}–{last().toLocaleString()} of {props.total.toLocaleString()}
        </span>
        <Show when={pages() > 1}>
          <span class="flex gap-2">
            <button type="button" class={button} disabled={props.page === 0} onClick={() => props.onPage(props.page - 1)}>
              ← Previous
            </button>
            <button type="button" class={button} disabled={props.page >= pages() - 1} onClick={() => props.onPage(props.page + 1)}>
              Next →
            </button>
          </span>
        </Show>
      </div>
    </Show>
  )
}

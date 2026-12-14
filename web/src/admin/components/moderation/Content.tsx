import { Show } from "solid-js"
import { parseJson } from "@welshman/lib"
import NoteContent from "@/shared/components/NoteContent"

// An event's content as note text, pretty-printed when it is a JSON object or array, or nothing when it is blank.
export default function Content(props: { content: string; tags: string[][] }) {
  const value = parseJson<unknown>(props.content)
  const json = value !== null && typeof value === "object" ? JSON.stringify(value, null, 2) : undefined

  return (
    <Show when={props.content.trim()}>
      <Show when={json} fallback={<NoteContent content={props.content} tags={props.tags} />}>
        <pre class="max-h-64 overflow-auto whitespace-pre-wrap break-words rounded bg-gray-50 p-2 font-mono text-xs text-gray-800">{json}</pre>
      </Show>
    </Show>
  )
}

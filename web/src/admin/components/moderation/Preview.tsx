import { createSignal, onCleanup, onMount, Show } from "solid-js"
import { fetchModerationBlob, type Upload } from "@/shared/lib/api"

function FileIcon() {
  return (
    <svg class="h-7 w-7 text-gray-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M14 2H6a2 2 0 00-2 2v16a2 2 0 002 2h12a2 2 0 002-2V8z" />
      <path d="M14 2v6h6" />
    </svg>
  )
}

// An upload as an image, unless its type rules that out or it won't load, or else as a file tile.
export default function Preview(props: { upload: Upload; relayId: string; class?: string }) {
  const [src, setSrc] = createSignal<string>()
  const [failed, setFailed] = createSignal(false)
  const couldBeImage = !props.upload.type || props.upload.type.startsWith("image/")

  let anchor: HTMLAnchorElement | undefined
  let objectUrl: string | undefined
  let disposed = false

  onCleanup(() => {
    disposed = true
    if (objectUrl) URL.revokeObjectURL(objectUrl)
  })

  onMount(() => {
    if (!couldBeImage || !anchor) return

    // Each preview proxies a whole blob, so fetch only what scrolls into view.
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return

        observer.disconnect()

        fetchModerationBlob(props.relayId, props.upload.sha256)
          .then((url) => {
            // Revoke rather than leak if the row went away mid-flight.
            if (disposed) return URL.revokeObjectURL(url)

            objectUrl = url
            setSrc(url)
          })
          .catch(() => setFailed(true))
      },
      {rootMargin: "300px"},
    )

    observer.observe(anchor)

    onCleanup(() => observer.disconnect())
  })

  return (
    <a
      ref={anchor}
      // The proxied bytes once loaded, or else the blob on its relay, which only members can open.
      href={src() ?? props.upload.url}
      target="_blank"
      rel="noreferrer"
      title="Open in a new tab"
      class={`flex shrink-0 items-center justify-center overflow-hidden rounded border border-gray-200 bg-gray-50 hover:border-gray-300 ${props.class ?? "h-20 w-20"}`}
    >
      <Show when={src() && !failed()} fallback={<FileIcon />}>
        <img src={src()} alt="" class="h-full w-full object-cover" onError={() => setFailed(true)} />
      </Show>
    </a>
  )
}

import { createSignal, For, Match, onCleanup, onMount, Switch } from "solid-js"
import { isImageURL, isVideoURL } from "applesauce-core/helpers/url"
import Icon from "@/admin/components/Icon"
import type { NostrEvent } from "@/shared/lib/api"
import { parseFiles } from "@/shared/lib/files"
import { extractUrls } from "@/shared/lib/urls"

// How a URL shows: as an image or a video by the MIME type the event gives it or its file extension, or else as a link.
function classify(url: string, mimeType: string | undefined): "image" | "video" | "link" {
  if (mimeType?.startsWith("image/") || isImageURL(url)) return "image"
  if (mimeType?.startsWith("video/") || isVideoURL(url)) return "video"
  return "link"
}

// One URL as a tile that opens it in a new tab: its image or a frame of its video once the strip loads, or else its domain.
function Thumbnail(props: { url: string; mimeType?: string; shouldLoad: boolean }) {
  const [failed, setFailed] = createSignal(false)
  const type = classify(props.url, props.mimeType)
  const shownType = () => (props.shouldLoad && !failed() ? type : "link")

  return (
    <a
      href={props.url}
      target="_blank"
      rel="noreferrer nofollow"
      title={props.url}
      class="relative flex h-16 w-16 shrink-0 items-center justify-center overflow-hidden rounded border border-gray-200 bg-gray-50 hover:border-gray-300"
    >
      <Switch>
        <Match when={shownType() === "image"}>
          <img src={props.url} alt="" class="h-full w-full object-cover" onError={() => setFailed(true)} />
        </Match>
        <Match when={shownType() === "video"}>
          <video src={props.url} preload="metadata" muted class="h-full w-full object-cover" onError={() => setFailed(true)} />
          <Icon name="video" class="absolute bottom-1 right-1 h-4 w-4 text-white drop-shadow" />
        </Match>
        <Match when={shownType() === "link"}>
          <span class="line-clamp-3 break-all px-1 text-center text-[10px] leading-tight text-gray-500">{new URL(props.url).hostname}</span>
        </Match>
      </Switch>
    </a>
  )
}

// Every URL an event mentions as a row of thumbnails, which load once the row comes within 300px of the viewport.
export default function Thumbnails(props: { event: NostrEvent }) {
  const urls = extractUrls(props.event)
  if (urls.length === 0) return null

  const files = parseFiles(props.event)
  const [shouldLoad, setShouldLoad] = createSignal(false)

  let strip!: HTMLDivElement

  onMount(() => {
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return

        observer.disconnect()
        setShouldLoad(true)
      },
      {rootMargin: "300px"},
    )

    observer.observe(strip)

    onCleanup(() => observer.disconnect())
  })

  return (
    <div ref={strip} class="flex gap-2 overflow-x-auto">
      <For each={urls}>
        {(url) => (
          <Thumbnail url={url} mimeType={files.find(file => file.get("url") === url)?.get("m")} shouldLoad={shouldLoad()} />
        )}
      </For>
    </div>
  )
}

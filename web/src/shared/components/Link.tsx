import type { JSX } from "solid-js"
import { parseHttpUrl } from "@/shared/lib/urls"

// A link someone else wrote, opening in a new tab, or only its text when its scheme isn't http or https, such as javascript:.
export default function Link(props: { url: string; children: JSX.Element }) {
  const url = parseHttpUrl(props.url)
  if (!url) return <>{props.children}</>

  return (
    <a
      href={url.toString()}
      target="_blank"
      rel="noreferrer nofollow"
      // The link text as written, with where it really goes on hover.
      title={url.toString()}
      class="text-blue-600 hover:underline"
    >
      {props.children}
    </a>
  )
}

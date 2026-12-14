import { uniq } from "@welshman/lib"
import type { NostrEvent } from "@/shared/lib/api"

// A URL as text writes it: up to whitespace, a quote, an angle bracket or a backslash, as JSON escapes leave, and not ending in punctuation.
const URL_PATTERN = /https?:\/\/[^\s"'<>\\]*[^\s"'<>\\.,;:!?()]/gi

// An http or https URL, or nothing when value isn't one, such as a javascript: link.
export function parseHttpUrl(value: string): URL | undefined {
  let url: URL
  try {
    url = new URL(value)
  } catch {
    return undefined
  }

  if (url.protocol !== "http:" && url.protocol !== "https:") return undefined

  return url
}

// Every http or https URL in an event's content and tags, once each, in the order they first appear.
export function extractUrls(event: NostrEvent): string[] {
  const texts = [event.content, ...event.tags.flat()]

  return uniq(texts.flatMap(text => text.match(URL_PATTERN) ?? []).filter(url => parseHttpUrl(url)))
}

import type { NostrEvent } from "@/shared/lib/api"

// A file's metadata as NIP-94 names its fields: url, m (its MIME type), size, dim, alt and the like.
export type FileMetadata = Map<string, string>

// The files an event's imeta tags (NIP-92) describe, as pictures and videos carry them.
function parseImeta(event: NostrEvent): FileMetadata[] {
  return event.tags
    .filter(tag => tag[0] === "imeta")
    .map(tag =>
      new Map(
        tag.slice(1).map((entry): [string, string] => {
          const [name, ...words] = entry.split(" ")
          return [name, words.join(" ")]
        }),
      ),
    )
}

// The file a file metadata event (NIP-94, kind 1063) describes in its own tags.
function parseFileMetadata(event: NostrEvent): FileMetadata {
  return new Map(event.tags.map((tag): [string, string] => [tag[0], tag[1]]))
}

// The files an event describes: a file metadata event's (NIP-94, kind 1063) own tags, or else its imeta tags (NIP-92).
export function parseFiles(event: NostrEvent): FileMetadata[] {
  return event.kind === 1063 ? [parseFileMetadata(event)] : parseImeta(event)
}

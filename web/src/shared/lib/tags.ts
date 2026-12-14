import type { NostrEvent } from "@/shared/lib/api"

// The value at index of an event's first tag named name.
export const tagValue = (event: NostrEvent, name: string, index = 1) => event.tags.find(tag => tag[0] === name)?.[index]

// The values of every tag an event has named name.
export const tagValues = (event: NostrEvent, name: string) => event.tags.filter(tag => tag[0] === name).map(tag => tag[1])

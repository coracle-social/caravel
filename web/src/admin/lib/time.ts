// Seconds in a day, the unit relay events are counted in.
export const DAY = 24 * 60 * 60

// The current unix time, in seconds.
export const now = () => Math.floor(Date.now() / 1000)

// The unix time a calendar month starts, `offset` months from the current one.
export const monthStart = (offset = 0) => {
  const date = new Date()
  return Math.floor(new Date(date.getFullYear(), date.getMonth() + offset, 1).getTime() / 1000)
}

// How many whole days ago a time was.
export const daysAgo = (secs: number) => Math.max(Math.floor((now() - secs) / DAY), 0)

// How long ago a time was, in the largest whole unit, or its date after a month.
export function shortAgo(secs: number) {
  const elapsed = Math.max(now() - secs, 0)
  if (elapsed < 60) return `${elapsed}s ago`
  if (elapsed < 3600) return `${Math.floor(elapsed / 60)}m ago`
  if (elapsed < DAY) return `${Math.floor(elapsed / 3600)}h ago`
  if (elapsed < 30 * DAY) return `${Math.floor(elapsed / DAY)}d ago`
  return new Date(secs * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric", year: elapsed > 300 * DAY ? "numeric" : undefined })
}

// A number of whole days in words, with under a day as "less than a day".
export const formatDays = (days: number) => (days === 0 ? "less than a day" : `${days} ${days === 1 ? "day" : "days"}`)

// A span of dates as "Nov 1 – Dec 1", with years only when they differ from this one.
export function shortPeriod(start: number, end: number) {
  const year = new Date().getFullYear()
  const format = (secs: number) => {
    const date = new Date(secs * 1000)
    return date.toLocaleDateString(undefined, { month: "short", day: "numeric", year: date.getFullYear() === year ? undefined : "numeric" })
  }
  return `${format(start)} – ${format(end)}`
}

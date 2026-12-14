import { onCleanup, onMount, type JSX } from "solid-js"

// Checked at every 5% step, since how much must show depends on the children's height.
const THRESHOLDS = Array.from({ length: 21 }, (_, step) => step / 20)

// Its children, calling `onDwell` once they have stayed on screen for `ms`: at least half of them, or half the viewport when they're taller than it.
export default function Dwell(props: { ms: number; onDwell: () => void; children: JSX.Element }) {
  let element!: HTMLDivElement
  let timer: ReturnType<typeof setTimeout> | undefined

  const stop = () => {
    clearTimeout(timer)
    timer = undefined
  }

  const isOnScreen = (entry: IntersectionObserverEntry) => {
    const viewport = entry.rootBounds?.height ?? window.innerHeight
    return entry.isIntersecting && entry.intersectionRect.height >= Math.min(entry.boundingClientRect.height, viewport) / 2
  }

  onMount(() => {
    const observer = new IntersectionObserver(
      entries => {
        if (!isOnScreen(entries[entries.length - 1])) return stop()
        if (timer !== undefined) return

        timer = setTimeout(() => {
          observer.disconnect()
          props.onDwell()
        }, props.ms)
      },
      { threshold: THRESHOLDS },
    )

    observer.observe(element)

    onCleanup(() => {
      stop()
      observer.disconnect()
    })
  })

  return <div ref={element}>{props.children}</div>
}

import { Show } from "solid-js"

// A trend as a line scaled to fit, or nothing with fewer than two values.
export default function Sparkline(props: { values: number[]; class?: string }) {
  const points = () => {
    const max = Math.max(...props.values)
    const min = Math.min(...props.values)
    const last = props.values.length - 1
    return props.values.map((value, i) => `${((i * 84) / last).toFixed(1)},${(27 - ((value - min) / (max - min || 1)) * 24).toFixed(1)}`).join(" ")
  }

  return (
    <Show when={props.values.length > 1}>
      <svg width="84" height="30" viewBox="0 0 84 30" aria-hidden="true" class={props.class}>
        <polyline points={points()} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </Show>
  )
}

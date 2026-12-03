import { A } from "@solidjs/router"
import { Show, type JSX } from "solid-js"

// A titled section of a page, with a note beside the title and a link to see more.
export default function Card(props: {
  title: JSX.Element
  note?: JSX.Element
  link?: { href: string; label: string }
  class?: string
  children: JSX.Element
}) {
  return (
    <section class={`min-w-0 rounded-[14px] border border-zinc-200 bg-white p-5 ${props.class ?? ""}`}>
      <div class="flex flex-wrap items-baseline gap-x-2.5 gap-y-1">
        <h2 class="text-[17px] font-semibold">{props.title}</h2>
        <Show when={props.note}>
          <span class="text-[13px] text-zinc-600">{props.note}</span>
        </Show>
        <Show when={props.link}>
          {link => (
            <A href={link().href} class="ml-auto text-[13px] font-medium text-blue-800 hover:text-blue-900 hover:underline">
              {link().label} →
            </A>
          )}
        </Show>
      </div>
      {props.children}
    </section>
  )
}

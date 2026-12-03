import { Show, type JSX } from "solid-js"

// An admin page: its title, what it shows, the controls beside the title, and its content.
export default function Page(props: { title: JSX.Element; subtitle?: JSX.Element; actions?: JSX.Element; before?: JSX.Element; children: JSX.Element }) {
  return (
    <div class="px-4 pb-12 pt-6 md:px-8 md:pt-7">
      <div class="mx-auto flex max-w-[1240px] flex-col gap-6">
        {props.before}
        <header class="flex flex-wrap items-center gap-4">
          <div class="min-w-0 flex-[1_1_260px]">
            <h1 class="text-[26px] font-bold tracking-tight">{props.title}</h1>
            <Show when={props.subtitle}>
              <p class="mt-0.5 text-sm text-zinc-600">{props.subtitle}</p>
            </Show>
          </div>
          {props.actions}
        </header>
        {props.children}
      </div>
    </div>
  )
}

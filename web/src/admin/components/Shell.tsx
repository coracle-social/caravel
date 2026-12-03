import { A, useLocation } from "@solidjs/router"
import { createMemo, For, Show, type JSX } from "solid-js"
import Avatar from "@/shared/components/Avatar"
import { account } from "@/shared/lib/account"
import { signOut } from "@/shared/lib/api"
import { ADMIN_BASE, ADMIN_URL, PLATFORM_LOGO, PLATFORM_NAME, pathWithin } from "@/shared/lib/config"
import { profileName, useProfileMetadata } from "@/shared/lib/profiles"
import { shortenNpub } from "@/shared/lib/pubkey"
import { loaded } from "@/shared/lib/resource"
import Icon, { type IconName } from "@/admin/components/Icon"
import { ProfilesProvider } from "@/admin/components/Profiles"
import { openBalance } from "@/admin/lib/overview"
import { invoices, relays, tenants } from "@/admin/lib/state"

// End the admin's session and return to the admin dashboard's sign-in.
export async function signOutOfAdmin() {
  await signOut()
  localStorage.clear()
  window.location.href = ADMIN_URL
}

type Section = {
  href: string
  label: string
  icon: IconName
  count?: () => string | undefined
  badge?: () => string | undefined
}

const compact = new Intl.NumberFormat(undefined, { notation: "compact" })

const SECTIONS: Section[] = [
  { href: "/", label: "Overview", icon: "overview" },
  {
    href: "/relays",
    label: "Relays",
    icon: "relays",
    count: () => {
      const list = loaded(relays)
      return list && compact.format(list.filter(relay => relay.purged_at == null).length)
    },
  },
  {
    href: "/tenants",
    label: "Tenants",
    icon: "tenants",
    count: () => {
      const list = loaded(tenants)
      return list && compact.format(list.length)
    },
  },
  {
    href: "/invoices",
    label: "Invoices",
    icon: "invoices",
    badge: () => {
      const count = openBalance(loaded(invoices) ?? []).count
      return count > 0 ? `${count} open` : undefined
    },
  },
  { href: "/moderation", label: "Moderation", icon: "moderation" },
  { href: "/activity", label: "Activity log", icon: "activity" },
]

// The admin dashboard's frame: a dark sidebar with its sections and the signed-in
// admin, which becomes a bar across the top on phones.
export default function Shell(props: { children: JSX.Element }) {
  const location = useLocation()
  const metadata = useProfileMetadata(() => account()?.pubkey)
  const name = createMemo(() => profileName(metadata()) || "Signed-in admin")

  const isCurrent = (href: string) => {
    const path = pathWithin(ADMIN_BASE, location.pathname)
    return href === "/" ? path === "/" : path === href || path.startsWith(`${href}/`)
  }

  const Brand = () => (
    <A href="/" class="flex shrink-0 items-center gap-2.5 text-white hover:no-underline">
      <img src={PLATFORM_LOGO} alt="" class="h-7 w-7 rounded-md" />
      <span class="text-[15px] font-semibold">{PLATFORM_NAME}</span>
      <span class="rounded bg-amber-400 px-1.5 py-0.5 text-[10px] font-bold tracking-wider text-zinc-900">ADMIN</span>
    </A>
  )

  return (
    <div class="min-h-screen bg-zinc-100 text-zinc-900">
      <nav aria-label="Admin sections" class="fixed inset-y-0 left-0 z-20 hidden w-[232px] flex-col gap-6 bg-zinc-900 px-3.5 py-5 text-zinc-200 md:flex">
        <div class="px-2">
          <Brand />
        </div>
        <ul class="flex flex-col gap-0.5">
          <For each={SECTIONS}>
            {section => (
              <li>
                <A
                  href={section.href}
                  aria-current={isCurrent(section.href) ? "page" : undefined}
                  class={`flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm hover:bg-zinc-800 hover:text-white ${isCurrent(section.href) ? "bg-zinc-800 font-medium text-white" : "text-zinc-300"}`}
                >
                  <Icon name={section.icon} />
                  <span class="flex-1">{section.label}</span>
                  <Show when={section.badge?.()}>
                    {badge => <span class="rounded-full bg-amber-300 px-2 py-px text-[11px] font-semibold text-zinc-900">{badge()}</span>}
                  </Show>
                  <Show when={section.count?.()}>{count => <span class="text-xs text-zinc-400">{count()}</span>}</Show>
                </A>
              </li>
            )}
          </For>
        </ul>
        <div class="mt-auto flex items-center gap-2.5 border-t border-zinc-800 px-2 pt-3">
          <Avatar profile={metadata()} pubkey={account()?.pubkey ?? "?"} class="h-8 w-8 shrink-0" fallbackClass="bg-zinc-700 text-xs font-semibold text-zinc-100" />
          <div class="min-w-0 flex-1">
            <p class="truncate text-[13px] text-zinc-100">{name()}</p>
            <p class="truncate text-xs text-zinc-400">{shortenNpub(account()?.pubkey ?? "")}</p>
          </div>
          <button type="button" onClick={signOutOfAdmin} title="Sign out" aria-label="Sign out" class="rounded-md p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-white">
            <Icon name="signOut" class="h-4 w-4" />
          </button>
        </div>
      </nav>

      <header class="sticky top-0 z-20 bg-zinc-900 text-zinc-200 md:hidden">
        <div class="flex h-14 items-center justify-between px-4">
          <Brand />
          <button type="button" onClick={signOutOfAdmin} class="rounded-md px-2 py-1 text-sm text-zinc-300 hover:bg-zinc-800 hover:text-white">
            Sign out
          </button>
        </div>
        <ul class="flex gap-1 overflow-x-auto px-3 pb-2">
          <For each={SECTIONS}>
            {section => (
              <li class="shrink-0">
                <A
                  href={section.href}
                  aria-current={isCurrent(section.href) ? "page" : undefined}
                  class={`block rounded-md px-3 py-1.5 text-sm ${isCurrent(section.href) ? "bg-zinc-800 font-medium text-white" : "text-zinc-400 hover:text-white"}`}
                >
                  {section.label}
                </A>
              </li>
            )}
          </For>
        </ul>
      </header>

      <main class="md:pl-[232px]">
        <ProfilesProvider>{props.children}</ProfilesProvider>
      </main>
    </div>
  )
}

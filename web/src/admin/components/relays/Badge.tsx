import { relayName, type Relay } from "@/shared/lib/api"

const COLORS = ["bg-[#4f6f52]", "bg-[#2f5a96]", "bg-[#b45309]", "bg-[#57534e]", "bg-[#7c3aed]", "bg-[#be185d]", "bg-[#0f766e]", "bg-[#475569]", "bg-[#9a3412]", "bg-[#3f6212]"]

// A relay's icon, or its initials on a color picked from its id.
export default function Badge(props: { relay: Relay; class?: string }) {
  const initials = () =>
    relayName(props.relay)
      .split(/[\s_-]+/)
      .filter(Boolean)
      .slice(0, 2)
      .map(word => word[0]?.toUpperCase())
      .join("")
  const color = () => COLORS[[...props.relay.id].reduce((hash, char) => (hash * 31 + char.charCodeAt(0)) >>> 0, 7) % COLORS.length]

  return props.relay.info_icon ? (
    <img src={props.relay.info_icon} alt="" class={`h-[30px] w-[30px] shrink-0 rounded-lg object-cover ${props.class ?? ""}`} />
  ) : (
    <span class={`flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-lg text-[11px] font-bold text-white ${color()} ${props.class ?? ""}`}>
      {initials()}
    </span>
  )
}

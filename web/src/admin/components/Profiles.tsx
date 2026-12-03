import { createContext, useContext, type JSX } from "solid-js"
import type { ProfileContent } from "applesauce-core/helpers/profile"
import { useProfileMetadataMap } from "@/shared/lib/profiles"
import { loaded } from "@/shared/lib/resource"
import { tenants } from "@/admin/lib/state"

type Profiles = () => Record<string, ProfileContent | undefined>

const ProfilesContext = createContext<Profiles>(() => ({}))

// Every tenant's profile, fetched once for all the admin's pages.
export function ProfilesProvider(props: { children: JSX.Element }) {
  const profiles = useProfileMetadataMap(() => (loaded(tenants) ?? []).map(tenant => tenant.pubkey))
  return <ProfilesContext.Provider value={profiles}>{props.children}</ProfilesContext.Provider>
}

// Tenants' profiles by pubkey, as far as they have loaded.
export const useProfiles = () => useContext(ProfilesContext)

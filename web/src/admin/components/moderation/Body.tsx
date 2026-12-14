import Article from "@/admin/components/moderation/bodies/Article"
import Files from "@/admin/components/moderation/bodies/Files"
import Follows from "@/admin/components/moderation/bodies/Follows"
import Highlight from "@/admin/components/moderation/bodies/Highlight"
import Note from "@/admin/components/moderation/bodies/Note"
import Other from "@/admin/components/moderation/bodies/Other"
import Profile from "@/admin/components/moderation/bodies/Profile"
import Reaction from "@/admin/components/moderation/bodies/Reaction"
import Report from "@/admin/components/moderation/bodies/Report"
import Repost from "@/admin/components/moderation/bodies/Repost"
import type { NostrEvent } from "@/shared/lib/api"
import { parseFiles } from "@/shared/lib/files"

// The body of an event's card, chosen by its kind.
export default function Body(props: { event: NostrEvent }) {
  switch (props.event.kind) {
    case 0:
      return <Profile event={props.event} />
    case 1:
    case 9:
    case 11:
    case 1111:
      return <Note event={props.event} />
    case 3:
      return <Follows event={props.event} />
    case 6:
    case 16:
      return <Repost event={props.event} />
    case 7:
      return <Reaction event={props.event} />
    case 20:
    case 21:
    case 22:
    case 1063:
      return <Files event={props.event} files={parseFiles(props.event)} />
    case 1984:
      return <Report event={props.event} />
    case 9802:
      return <Highlight event={props.event} />
    case 30023:
      return <Article event={props.event} />
    default:
      return <Other event={props.event} />
  }
}

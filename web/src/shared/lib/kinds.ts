// Names for the kinds relays carry most; any other shows its number.
export function kindLabel(kind: number) {
  switch (kind) {
    case 0:
      return "Profile"
    case 1:
      return "Note"
    case 3:
      return "Follow list"
    case 4:
      return "Direct message"
    case 5:
      return "Deletion"
    case 6:
      return "Repost"
    case 7:
      return "Reaction"
    case 9:
      return "Chat message"
    case 11:
      return "Thread"
    case 16:
      return "Generic repost"
    case 20:
      return "Picture"
    case 21:
      return "Video"
    case 22:
      return "Short video"
    case 1059:
      return "Gift wrap"
    case 1063:
      return "File"
    case 1111:
      return "Comment"
    case 1984:
      return "Report"
    case 9802:
      return "Highlight"
    case 30023:
      return "Article"
    case 30078:
      return "App data"
    default:
      return `Kind ${kind}`
  }
}

import { Permission, Role } from '@appwrite.io/console'

const PUBLIC_READ = Permission.read(Role.any())

/**
 * Every playback request (manifest, segments, captions, thumbnails, timeline)
 * is authorized against the video's own read permissions, never the source
 * file's. Project members and API keys skip the check. Visitors are guests,
 * so only read for Any lets them watch on the player page and in embeds.
 */
export function isVideoPublic(video: { $permissions: string[] }): boolean {
  return video.$permissions.includes(PUBLIC_READ)
}

/** Who the embed player streams as: the app user a JWT names, a project member, or a visitor. */
export type EmbedStreamViewer = 'jwt' | 'console' | 'visitor' | 'denied'

/**
 * Who the embed player's first stream request is for, from the reads that
 * already ran. The player never learns it from a failed stream: a private
 * video answers a visitor with a 404, which looks like a missing manifest.
 *
 * - A JWT the API accepted streams as that user, never as the Console.
 * - Without a JWT, a read in admin mode only succeeds for a project member,
 *   or for anyone when the video grants read to Any. A public video streams as
 *   a visitor either way; a private one is the member's, in admin mode.
 * - A refused read, or a refused JWT, falls back to a visitor, which plays
 *   only a public video.
 */
export function embedStreamViewer(reads: {
  /** The URL carries a JWT. */
  jwt: boolean
  /** The API accepted that JWT and returned the video. */
  jwtAccepted: boolean
  /** The video read in admin mode, when that read succeeded. */
  adminVideo?: { $permissions: string[] } | null
  /** The video was read as a visitor. */
  visitorRead: boolean
}): EmbedStreamViewer {
  if (reads.jwt) {
    if (reads.jwtAccepted) return 'jwt'
  } else if (reads.adminVideo) {
    return isVideoPublic(reads.adminVideo) ? 'visitor' : 'console'
  }
  return reads.visitorRead ? 'visitor' : 'denied'
}

/**
 * Read roles other than Any, such as Users, a team or a user. They grant
 * playback only where the viewer has a session for the project: in your app,
 * not on the Console player page.
 */
export function hasSignedInReaders(video: { $permissions: string[] }): boolean {
  return video.$permissions.some(
    (permission) =>
      permission !== PUBLIC_READ && permission.startsWith('read('),
  )
}

/** The video's permissions with public read added or removed. */
export function withPublicPlayback(
  permissions: string[],
  enabled: boolean,
): string[] {
  const rest = permissions.filter((permission) => permission !== PUBLIC_READ)
  return enabled ? [...rest, PUBLIC_READ] : rest
}

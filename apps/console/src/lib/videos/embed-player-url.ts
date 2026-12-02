import { getApiEndpoint, getProjectRegion } from '@/lib/appwrite/sdk'
import { buildConsoleUrl } from '@/lib/utils/context-menu'
import {
  embedPlayerSearchParams,
  type EmbedPlayerOptions,
} from './embed-player-options'

const REGION_CHARACTERS = 'abcdefghijklmnopqrstuvwxyz0123456789-'
const REGION_MAX_LENGTH = 32

/**
 * A region code from a player link (`fra`), or undefined when the value is not
 * one. The region becomes a host label (`fra.cloud.appwrite.io`), so only
 * letters, digits and hyphens pass: a dot or a slash would send the player's
 * requests, and the session header that goes with them, to another host.
 */
export function parseEmbedPlayerRegion(value: unknown): string | undefined {
  if (typeof value !== 'string') return undefined
  const region = value.trim().toLowerCase()
  if (region === '' || region.length > REGION_MAX_LENGTH) return undefined
  const valid = [...region].every((character) =>
    REGION_CHARACTERS.includes(character),
  )
  return valid ? region : undefined
}

/**
 * The project's region, when it selects another API host. A self-hosted
 * instance has one host, so its links carry no region.
 */
function embedPlayerRegion(projectId: string): string | undefined {
  const region = parseEmbedPlayerRegion(getProjectRegion(projectId))
  if (!region || getApiEndpoint(region) === getApiEndpoint()) return undefined
  return region
}

/** Public embed player (`/player` and `/player/:videoId`). */
export function isEmbedPlayerPath(
  pathname: string | null | undefined,
): boolean {
  if (!pathname) return false
  return pathname === '/player' || pathname.startsWith('/player/')
}

/**
 * Query string of the public embed player: the project, its region, then the
 * options. A visitor cannot look the project up, so the link is the only place
 * the player page can learn the region from. Without it playback goes to the
 * global API host, where the CDN stores no segment.
 */
export function getVideoEmbedPlayerQuery(
  projectId: string,
  options: EmbedPlayerOptions = {},
): string {
  const params = new URLSearchParams()
  params.set('project', projectId)
  const region = embedPlayerRegion(projectId)
  if (region) params.set('region', region)
  for (const [key, value] of embedPlayerSearchParams(options)) {
    params.set(key, value)
  }
  return `?${params.toString()}`
}

/** Full console URL for the public embed player (`/player/:videoId?project=…`). */
export function getVideoEmbedPlayerUrl(
  projectId: string,
  videoId: string,
  options?: EmbedPlayerOptions,
): string {
  const path = `/player/${encodeURIComponent(videoId)}${getVideoEmbedPlayerQuery(projectId, options)}`
  return buildConsoleUrl(path)
}

export function buildVideoEmbedIframeHtml(
  playerUrl: string,
  title: string,
): string {
  const safeTitle = title.replace(/"/g, '&quot;')
  return `<iframe
  src="${playerUrl}"
  title="${safeTitle}"
  allow="autoplay; fullscreen; picture-in-picture"
  allowfullscreen
  style="width:100%;aspect-ratio:16/9;border:0;"
></iframe>`
}

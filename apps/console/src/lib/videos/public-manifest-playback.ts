import {
  VideoOutput,
  VideoRenditionStatus,
  type Models,
  type VideoCodecId,
  type VideoTimelineStatus,
} from '@appwrite.io/console'

/**
 * Playback for a visitor who may not read the video document.
 *
 * Guests have the `videos.play` scope but not `videos.read`, so the embed
 * player cannot load the video or list its renditions for them. A master
 * manifest is a playback route, authorized by the video's own read
 * permission, and it names every ready rendition of its output with its
 * resolution: enough for the player to start a public video.
 */
export interface PublicManifestPlayback {
  video: Models.Video
  renditions: Models.VideoRendition[]
}

/**
 * The outputs a visitor's playback is looked for in, first match wins. Same
 * order as `resolvePreferredPlaybackOutput`, so a visitor starts on the output
 * a member would. A video encoded only as CMAF or DASH has no HLS manifest.
 */
export const PUBLIC_PLAYBACK_OUTPUTS = [
  VideoOutput.Hls,
  VideoOutput.Cmaf,
  VideoOutput.Dash,
] as const

export type PublicPlaybackOutput = (typeof PUBLIC_PLAYBACK_OUTPUTS)[number]

interface MasterRendition {
  $id: string
  width: number
  height: number
}

const STREAM_INF = '#EXT-X-STREAM-INF:'
const RESOLUTION = 'RESOLUTION='
const RENDITIONS_SEGMENT = '/renditions/'
const REPRESENTATION = '<Representation '
const BASE_URL = '<BaseURL>'

function parseResolution(attributes: string): {
  width: number
  height: number
} {
  const start = attributes.indexOf(RESOLUTION)
  if (start < 0) return { width: 0, height: 0 }
  const value = attributes.slice(start + RESOLUTION.length).split(',')[0] ?? ''
  const [width, height] = value
    .split('x')
    .map((part) => Number.parseInt(part, 10))
  return {
    width: Number.isFinite(width) ? width : 0,
    height: Number.isFinite(height) ? height : 0,
  }
}

function renditionIdFromUri(uri: string): string | null {
  const start = uri.indexOf(RENDITIONS_SEGMENT)
  if (start < 0) return null
  const id = uri.slice(start + RENDITIONS_SEGMENT.length).split('/')[0]
  return id || null
}

/** A rendition can be listed more than once (per stream); its largest picture is kept. */
function keepLargest(
  byId: Map<string, MasterRendition>,
  rendition: MasterRendition,
) {
  const known = byId.get(rendition.$id)
  if (
    !known ||
    rendition.width * rendition.height > known.width * known.height
  ) {
    byId.set(rendition.$id, rendition)
  }
}

function largestFirst(byId: Map<string, MasterRendition>): MasterRendition[] {
  return [...byId.values()].sort(
    (a, b) => b.width * b.height - a.width * a.height,
  )
}

/**
 * The ready renditions an HLS master playlist lists, largest picture first.
 * CMAF's `master.m3u8` is the same kind of playlist.
 */
export function parseHlsMasterRenditions(manifest: string): MasterRendition[] {
  const lines = manifest.split('\n').map((line) => line.trim())
  const byId = new Map<string, MasterRendition>()

  lines.forEach((line, index) => {
    if (!line.startsWith(STREAM_INF)) return
    const uri = lines
      .slice(index + 1)
      .find((next) => next !== '' && !next.startsWith('#'))
    const id = uri ? renditionIdFromUri(uri) : null
    if (!id) return
    const { width, height } = parseResolution(line.slice(STREAM_INF.length))
    keepLargest(byId, { $id: id, width, height })
  })

  return largestFirst(byId)
}

/** A whole-number attribute of an opening tag, or 0 when it has none. */
function numberAttribute(tag: string, name: string): number {
  const marker = ` ${name}="`
  const start = tag.indexOf(marker)
  if (start < 0) return 0
  const value = Number.parseInt(tag.slice(start + marker.length), 10)
  return Number.isFinite(value) ? value : 0
}

/**
 * The ready renditions a DASH manifest lists, largest picture first. Each
 * representation names its rendition in the `<BaseURL>` its segments resolve
 * against; an audio representation has no picture size.
 */
export function parseDashManifestRenditions(
  manifest: string,
): MasterRendition[] {
  const byId = new Map<string, MasterRendition>()

  for (const representation of manifest.split(REPRESENTATION).slice(1)) {
    const tag = representation.slice(0, representation.indexOf('>'))
    const base = representation.indexOf(BASE_URL)
    const id =
      base < 0
        ? null
        : renditionIdFromUri(representation.slice(base + BASE_URL.length))
    if (!id) continue
    keepLargest(byId, {
      $id: id,
      width: numberAttribute(tag, 'width'),
      height: numberAttribute(tag, 'height'),
    })
  }

  return largestFirst(byId)
}

/**
 * Video and renditions the player can start from, or null when none is ready.
 * `manifest` is the master manifest of `output`: an HLS playlist for HLS and
 * CMAF, an MPD for DASH.
 */
export function publicManifestPlayback(
  videoId: string,
  manifest: string,
  output: PublicPlaybackOutput = VideoOutput.Hls,
): PublicManifestPlayback | null {
  const ready =
    output === VideoOutput.Dash
      ? parseDashManifestRenditions(manifest)
      : parseHlsMasterRenditions(manifest)
  if (ready.length === 0) return null
  const largest = ready[0]

  const video: Models.Video = {
    $id: videoId,
    $createdAt: '',
    $updatedAt: '',
    $permissions: [],
    bucketId: '',
    fileId: '',
    name: '',
    size: 0,
    format: '',
    duration: 0,
    width: largest.width,
    height: largest.height,
    aspectRatio: '',
    videoCodec: '',
    videoFormat: '',
    videoFormatProfile: '',
    videoBitRate: 0,
    videoFrameRate: 0,
    videoFrameRateMode: '',
    audioCodec: '',
    audioFormat: '',
    audioBitRate: 0,
    audioSampleRate: 0,
    // Unknown for a public manifest; the timeline state reads empty as unknown.
    timelineStatus: '' as VideoTimelineStatus,
    timelineError: '',
  }

  const renditions: Models.VideoRendition[] = ready.map((rendition) => ({
    $id: rendition.$id,
    $createdAt: '',
    $updatedAt: '',
    videoId,
    profileId: '',
    name: '',
    startedAt: '',
    endedAt: '',
    width: rendition.width,
    height: rendition.height,
    videoBitRate: 0,
    audioBitRate: 0,
    targetDuration: 0,
    status: VideoRenditionStatus.Ready,
    error: '',
    progress: 100,
    output,
    codec: '' as VideoCodecId,
    size: 0,
  }))

  return { video, renditions }
}

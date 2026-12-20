import {
  VideoOutput,
  VideoProtection,
  VideoRenditionStatus,
  type Models,
  type VideoCodecId,
  type VideoTimelineStatus,
} from '@appwrite.io/console'

/**
 * Playback for a visitor who may not call the Videos SDK.
 *
 * Guests hold `videos.read` and can load a video that grants them read, but
 * the embed player still starts from the HLS master playlist. That route is
 * authorized by the video's own read permission and names every ready HLS
 * rendition with its resolution: enough for the player to start a public video.
 * A protected video has no HLS output, so what this builds is always clear.
 */
export interface PublicHlsPlayback {
  video: Models.Video
  renditions: Models.VideoRendition[]
}

interface MasterRendition {
  $id: string
  width: number
  height: number
}

const STREAM_INF = '#EXT-X-STREAM-INF:'
const RESOLUTION = 'RESOLUTION='
const RENDITIONS_SEGMENT = '/renditions/'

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

/** The ready HLS renditions a master playlist lists, largest picture first. */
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
    const known = byId.get(id)
    if (!known || width * height > known.width * known.height) {
      byId.set(id, { $id: id, width, height })
    }
  })

  return [...byId.values()].sort(
    (a, b) => b.width * b.height - a.width * a.height,
  )
}

/** Video and renditions the player can start from, or null when none is ready. */
export function publicHlsPlayback(
  videoId: string,
  manifest: string,
): PublicHlsPlayback | null {
  const ready = parseHlsMasterRenditions(manifest)
  if (ready.length === 0) return null
  const largest = ready[0]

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
    output: VideoOutput.Hls,
    codec: '' as VideoCodecId,
    size: 0,
    encryption: '',
  }))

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
    protection: VideoProtection.None,
    // The model lists them lowest resolution first
    renditions: [...renditions].reverse(),
  }

  return { video, renditions }
}

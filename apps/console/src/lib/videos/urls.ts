import { VideoOutput } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export type VideoMasterManifestKind = 'hls' | 'dash' | 'cmaf-hls' | 'cmaf-dash'

export const VIDEO_MASTER_MANIFESTS: Array<{
  kind: VideoMasterManifestKind
  output: VideoOutput
  label: string
  file: string
}> = [
  { kind: 'hls', output: VideoOutput.Hls, label: 'HLS', file: 'master.m3u8' },
  { kind: 'dash', output: VideoOutput.Dash, label: 'DASH', file: 'master.mpd' },
  {
    kind: 'cmaf-hls',
    output: VideoOutput.Cmaf,
    label: 'CMAF (HLS)',
    file: 'master.m3u8',
  },
  {
    kind: 'cmaf-dash',
    output: VideoOutput.Cmaf,
    label: 'CMAF (DASH)',
    file: 'master.mpd',
  },
]

/** The SDK appends every client config param, including unset ones like `impersonateuserid=`. */
function withoutEmptyParams(url: URL | string): string {
  const parsed = new URL(String(url))
  for (const [key, value] of [...parsed.searchParams.entries()]) {
    if (value === '') parsed.searchParams.delete(key)
  }
  return parsed.toString()
}

/** Public master manifest URL, as a client app would request it. */
export function getVideoMasterManifestUrl(
  projectId: string,
  videoId: string,
  kind: VideoMasterManifestKind,
): string {
  const videos = sdk.forProject(projectId).videos
  switch (kind) {
    case 'hls':
      return withoutEmptyParams(videos.getHlsManifest({ videoId }))
    case 'dash':
      return withoutEmptyParams(videos.getDashManifest({ videoId }))
    case 'cmaf-hls':
      return withoutEmptyParams(videos.getCmafHlsManifest({ videoId }))
    case 'cmaf-dash':
      return withoutEmptyParams(videos.getCmafDashManifest({ videoId }))
  }
}

/**
 * Where a player posts license requests for a protected video's `output`
 * (`dash` or `cmaf`) and DRM `system`. The license routes sit beside the DASH
 * master, so the URL keeps its region host and project binding. The routes are
 * POSTs, which the SDK has no URL method for.
 */
export function getVideoLicenseUrl(
  projectId: string,
  videoId: string,
  output: 'dash' | 'cmaf',
  system: 'widevine' | 'playready' | 'fairplay' | 'clearkey',
): string {
  return replaceMasterFile(
    getVideoMasterManifestUrl(
      projectId,
      videoId,
      output === 'dash' ? 'dash' : 'cmaf-dash',
    ),
    `licenses/${system}`,
  )
}

/** The FairPlay application certificate Apple devices fetch before a license (CMAF only). */
export function getVideoFairPlayCertificateUrl(
  projectId: string,
  videoId: string,
): string {
  return replaceMasterFile(
    getVideoMasterManifestUrl(projectId, videoId, 'cmaf-dash'),
    'licenses/fairplay/certificate',
  )
}

/**
 * What a player needs to play a protected video with FairPlay: CMAF's own HLS
 * playlist, its license URL and its certificate. FairPlay plays `cmaf` only:
 * `dash` is `cenc`, which it cannot decrypt, and the `hls` output is never
 * protected.
 */
export function getVideoFairPlayPlayback(
  projectId: string,
  videoId: string,
): { manifestUrl: string; licenseUrl: string; certificateUrl: string } {
  return {
    manifestUrl: getVideoMasterManifestUrl(projectId, videoId, 'cmaf-hls'),
    licenseUrl: getVideoLicenseUrl(projectId, videoId, 'cmaf', 'fairplay'),
    certificateUrl: getVideoFairPlayCertificateUrl(projectId, videoId),
  }
}

function replaceMasterFile(manifest: string, file: string): string {
  const url = new URL(manifest)
  const path = url.pathname
  url.pathname = path.slice(0, path.lastIndexOf('/') + 1) + file
  return url.toString()
}

/** Per-rendition media playlist. DASH has no per-stream playlist, so it returns null. */
export function getVideoRenditionPlaylistUrl(
  projectId: string,
  videoId: string,
  renditionId: string,
  output: string,
  streamIndex = 0,
): string | null {
  const videos = sdk.forProject(projectId).videos
  if (output === 'hls') {
    return withoutEmptyParams(
      videos.getStreamManifest({ videoId, renditionId, streamIndex }),
    )
  }
  if (output === 'cmaf') {
    return withoutEmptyParams(
      videos.getCmafStreamManifest({ videoId, renditionId, streamIndex }),
    )
  }
  return null
}

export function getVideoCaptionManifestUrl(
  projectId: string,
  videoId: string,
  captionId: string,
  output: string,
): string {
  return withoutEmptyParams(
    sdk.forProject(projectId).videos.getCaptionManifest({
      videoId,
      output: output as VideoOutput,
      captionId,
    }),
  )
}

export function getVideoCaptionSegmentUrl(
  projectId: string,
  videoId: string,
  captionId: string,
  output: VideoOutput,
  segmentId: string,
): string {
  return withoutEmptyParams(
    sdk.forProject(projectId).videos.getCaptionSegment({
      videoId,
      output,
      captionId,
      segmentId,
    }),
  )
}

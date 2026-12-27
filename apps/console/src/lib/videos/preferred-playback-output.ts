import type { PlaybackOutput } from '@/lib/videos/playback-output'
import { getVideoEncryption } from '@/lib/videos/drm'

export type ReadyRenditionIdsByOutput = Record<'hls' | 'dash' | 'cmaf', string[]>

/** Pick the best adaptive format when the user has not chosen one explicitly. */
export function resolvePreferredPlaybackOutput(
  readyIds: ReadyRenditionIdsByOutput,
): PlaybackOutput {
  if (readyIds.hls.length > 0) return 'hls'
  if (readyIds.cmaf.length > 0) return 'cmaf'
  if (readyIds.dash.length > 0) return 'dash'
  return 'source'
}

/**
 * Ready renditions by output. For a protected video only the encrypted ones
 * count, as the API serves them: CMAF with `cbcs`, DASH with `cenc`.
 */
export function groupReadyRenditionIds(
  renditions: Array<{
    $id: string
    output: string
    status: string
    encryption?: string | null
  }>,
  protectedVideo = false,
): ReadyRenditionIdsByOutput {
  const byOutput: ReadyRenditionIdsByOutput = { hls: [], dash: [], cmaf: [] }
  for (const rendition of renditions) {
    if (rendition.status !== 'ready') continue
    const key = rendition.output as keyof ReadyRenditionIdsByOutput
    if (!(key in byOutput)) continue
    if (protectedVideo) {
      // HLS has no encryption: a protected video never plays it.
      const encryption = getVideoEncryption(key)
      if (!encryption || rendition.encryption !== encryption) continue
    }
    byOutput[key].push(rendition.$id)
  }
  for (const key of Object.keys(byOutput) as Array<keyof ReadyRenditionIdsByOutput>) {
    byOutput[key].sort()
  }
  return byOutput
}

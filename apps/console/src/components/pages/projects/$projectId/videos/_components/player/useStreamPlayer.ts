import { useMemo, type RefObject } from 'react'
import {
  inferSegmentMediaKindForUrl,
  useDashPlayer,
  type StreamPlayerState,
  type StreamEventEntry,
  type StreamLevelDetailsInfo,
  type StreamSegmentInfo,
  type StreamSegmentMediaKind,
  type StreamTrackInfo,
  type StreamVariantInfo,
  type StreamDrmInfo,
  type PlaybackStats,
  withConsoleVideoAccess,
} from './useDashPlayer'
import { useHlsPlayer, type HlsPlayerState } from './useHlsPlayer'
import type { VideoStreamAccess } from '@/lib/videos/video-stream-access'

export type {
  StreamPlayerState,
  StreamEventEntry,
  StreamLevelDetailsInfo,
  StreamSegmentInfo,
  StreamSegmentMediaKind,
  StreamTrackInfo,
  StreamVariantInfo,
  StreamDrmInfo,
  PlaybackStats,
}
export { withConsoleVideoAccess }

export type PlayerSource =
  | { url: string; type: 'file' }
  | { url: string; type: 'hls' }
  | { url: string; type: 'dash' }

function mapHlsState(state: HlsPlayerState): StreamPlayerState {
  return {
    engine: state.engine,
    playerVersion: state.hlsVersion,
    levels: state.levels.map((level, index) => ({
      ...level,
      trackId: index,
    })),
    levelDetails: state.levelDetails,
    audioTracks: state.audioTracks,
    subtitleTracks: state.subtitleTracks,
    currentAudioTrack: state.currentAudioTrack,
    currentSubtitleTrack: state.currentSubtitleTrack,
    fragments: state.fragments.map((fragment) => ({
      ...fragment,
      mediaKind: inferSegmentMediaKindForUrl(fragment.url, fragment.type),
    })),
    events: state.events,
    stats: state.stats,
    fatalError: state.fatalError,
    fatalStatus: state.fatalStatus,
    loadStartedAt: state.loadStartedAt,
    requestedAt: state.requestedAt,
    manifestLoadedAt: state.manifestLoadedAt,
    firstFrameAt: state.firstFrameAt,
    // Protected videos never play through hls.js.
    drm: null,
    fatalDrm: null,
  }
}

/**
 * HLS and progressive files use hls.js; DASH uses Shaka Player. A `jwt`
 * streams as that app user (see `videoStreamRequest`).
 */
export function useStreamPlayer(
  videoRef: RefObject<HTMLVideoElement | null>,
  source: PlayerSource | null,
  reloadToken: number,
  access: VideoStreamAccess = 'console',
  jwt: string | null = null,
) {
  const hlsSource = useMemo(() => {
    if (!source || source.type === 'dash') return null
    return {
      url: source.url,
      type: source.type === 'file' ? ('file' as const) : ('hls' as const),
    }
  }, [source])

  const dashSource = useMemo(() => {
    if (source?.type !== 'dash') return null
    return { url: source.url, type: 'dash' as const }
  }, [source])

  const hls = useHlsPlayer(videoRef, hlsSource, reloadToken, access, jwt)
  const dash = useDashPlayer(videoRef, dashSource, reloadToken, access, jwt)
  const hlsState = useMemo(() => mapHlsState(hls.state), [hls.state])

  if (source?.type === 'dash') return dash

  return {
    ...hls,
    state: hlsState,
  }
}

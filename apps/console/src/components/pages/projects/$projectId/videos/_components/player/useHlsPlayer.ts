import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import type Hls from 'hls.js'
import type { ErrorData, Level, LevelDetails, MediaPlaylist } from 'hls.js'
import {
  PLAYBACK_FAILED,
  PLAYBACK_LOAD_FAILED,
  playbackFatalMessage,
} from '@/lib/videos/embed-player-errors'
import { eventTime, watchFirstFrame } from '@/lib/videos/first-frame'
import { mediaReleased } from '@/lib/videos/media-release'
import {
  readDownlinkMbps,
  readSavedBandwidth,
  saveBandwidth,
  startBandwidth,
} from '@/lib/videos/start-bandwidth'
import {
  applyVideoStreamAccess,
  videoStreamRequest,
  type VideoStreamAccess,
} from '@/lib/videos/video-stream-access'

const MAX_EVENTS = 200
const MAX_FRAGMENTS = 60
const STATS_INTERVAL_MS = 500

/** @deprecated Use `applyVideoStreamAccess(url, 'console')` from `@/lib/videos/video-stream-access`. */
export function withConsoleVideoAccess(url: string): string {
  return applyVideoStreamAccess(url, 'console')
}

export type HlsLevelInfo = {
  index: number
  width: number
  height: number
  bitrate: number
  averageBitrate: number
  frameRate: number
  videoCodec?: string
  audioCodec?: string
  name: string
  url: string
}

export type HlsLevelDetailsInfo = {
  level: number
  version: number | null
  type: string | null
  live: boolean
  targetDuration: number
  totalDuration: number
  fragments: number
  startSN: number
  endSN: number
  loadedAt: number
}

export type HlsFragmentInfo = {
  sn: number | string
  level: number
  type: string
  start: number
  duration: number
  bytes: number
  loadMs: number
  firstByteMs: number
  url: string
  at: number
}

export type HlsEventEntry = {
  at: number
  kind: 'info' | 'warning' | 'error'
  name: string
  detail?: string
}

export type HlsTrackInfo = {
  id: number
  name: string
  lang?: string
  default: boolean
}

export type PlaybackStats = {
  currentTime: number
  duration: number
  bufferedAhead: number
  bufferedRanges: Array<[number, number]>
  readyState: number
  networkState: number
  paused: boolean
  playbackRate: number
  videoWidth: number
  videoHeight: number
  droppedFrames: number
  totalFrames: number
  bandwidthEstimate: number | null
  currentLevel: number
  loadLevel: number
  nextLevel: number
  autoLevelEnabled: boolean
  latency: number | null
}

export type HlsPlayerState = {
  engine: 'hls.js' | 'native' | null
  hlsVersion: string | null
  levels: HlsLevelInfo[]
  levelDetails: Record<number, HlsLevelDetailsInfo>
  audioTracks: HlsTrackInfo[]
  subtitleTracks: HlsTrackInfo[]
  currentAudioTrack: number
  currentSubtitleTrack: number
  fragments: HlsFragmentInfo[]
  events: HlsEventEntry[]
  stats: PlaybackStats | null
  fatalError: string | null
  /** HTTP status of the request that failed playback, when known. */
  fatalStatus: number | null
  loadStartedAt: number | null
  /** When the stream itself was first requested, after the player library loaded. */
  requestedAt: number | null
  /**
   * When the manifest's last byte arrived. Without hls.js the browser loads
   * the manifest out of sight, so `loadedmetadata` stands in for it.
   */
  manifestLoadedAt: number | null
  /** When the first frame was ready to show (see `watchFirstFrame`). */
  firstFrameAt: number | null
}

const INITIAL_STATE: HlsPlayerState = {
  engine: null,
  hlsVersion: null,
  levels: [],
  levelDetails: {},
  audioTracks: [],
  subtitleTracks: [],
  currentAudioTrack: -1,
  currentSubtitleTrack: -1,
  fragments: [],
  events: [],
  stats: null,
  fatalError: null,
  fatalStatus: null,
  loadStartedAt: null,
  requestedAt: null,
  manifestLoadedAt: null,
  firstFrameAt: null,
}

function toLevelInfo(level: Level, index: number): HlsLevelInfo {
  return {
    index,
    width: level.width,
    height: level.height,
    bitrate: level.bitrate,
    averageBitrate: level.averageBitrate,
    frameRate: level.frameRate,
    videoCodec: level.videoCodec,
    audioCodec: level.audioCodec,
    name: level.name,
    url: level.uri,
  }
}

function toTrackInfo(track: MediaPlaylist): HlsTrackInfo {
  return {
    id: track.id,
    name: track.name,
    lang: track.lang,
    default: track.default,
  }
}

function toDetailsInfo(
  level: number,
  details: LevelDetails,
): HlsLevelDetailsInfo {
  return {
    level,
    version: details.version,
    type: details.type,
    live: details.live,
    targetDuration: details.targetduration,
    totalDuration: details.totalduration,
    fragments: details.fragments.length,
    startSN: details.startSN,
    endSN: details.endSN,
    loadedAt: Date.now(),
  }
}

function describeError(data: ErrorData): string {
  const status = data.response?.code ? ` (HTTP ${data.response.code})` : ''
  const message = data.error?.message ? `: ${data.error.message}` : ''
  return `${data.type} / ${data.details}${status}${message}`
}

function readBuffered(video: HTMLVideoElement): Array<[number, number]> {
  const ranges: Array<[number, number]> = []
  for (let i = 0; i < video.buffered.length; i++) {
    ranges.push([video.buffered.start(i), video.buffered.end(i)])
  }
  return ranges
}

/** hls.js 1.7+ uses FetchLoader in modern browsers; xhrSetup alone is not enough. */
function hlsLoaderConfig(
  access: VideoStreamAccess,
  jwt: string | null,
): {
  enableWorker: boolean
  fetchSetup: (context: { url: string }, initParams: RequestInit) => Request
  xhrSetup: (xhr: XMLHttpRequest, url: string) => void
} {
  const rewrite = (url: string) => applyVideoStreamAccess(url, access)
  const { credentials, headers } = videoStreamRequest(jwt)
  return {
    enableWorker: true,
    fetchSetup: (context, initParams) => {
      initParams.credentials = credentials
      const requestHeaders = new Headers(initParams.headers)
      for (const [name, value] of Object.entries(headers)) {
        requestHeaders.set(name, value)
      }
      initParams.headers = requestHeaders
      return new Request(rewrite(context.url), initParams)
    },
    xhrSetup: (xhr, url) => {
      xhr.open('GET', rewrite(url), true)
      xhr.withCredentials = credentials === 'include'
      for (const [name, value] of Object.entries(headers)) {
        xhr.setRequestHeader(name, value)
      }
    },
  }
}

function ensurePlaybackAudio(hls: Hls | null) {
  if (!hls || hls.audioTracks.length === 0) return
  if (hls.audioTrack >= 0) return
  const defaultIndex = hls.audioTracks.findIndex((track) => track.default)
  hls.audioTrack = defaultIndex >= 0 ? defaultIndex : 0
}

/**
 * Attach an HLS source to a `<video>` element with hls.js and collect the
 * telemetry shown in the stream debug panel (levels, playlists, fragments,
 * events, buffer and frame stats).
 */
export type PlayerSource = { url: string; type: 'hls' | 'file' }

export function useHlsPlayer(
  videoRef: RefObject<HTMLVideoElement | null>,
  source: PlayerSource | null,
  reloadToken: number,
  access: VideoStreamAccess = 'console',
  jwt: string | null = null,
) {
  const src = source?.url ?? null
  const sourceType = source?.type ?? null
  const hlsRef = useRef<Hls | null>(null)
  const [state, setState] = useState<HlsPlayerState>(INITIAL_STATE)

  const pushEvent = useCallback((entry: Omit<HlsEventEntry, 'at'>) => {
    setState((prev) => ({
      ...prev,
      events: [{ ...entry, at: Date.now() }, ...prev.events].slice(
        0,
        MAX_EVENTS,
      ),
    }))
  }, [])

  useEffect(() => {
    const video = videoRef.current
    if (!video || !src) {
      setState(INITIAL_STATE)
      return
    }

    let cancelled = false
    let hls: Hls | null = null
    // Startup is timed on the monotonic clock hls.js and the browser stamp
    // their events with, and kept as wall-clock times counted from
    // `loadStartedAt`, so the gaps between milestones stay exact.
    const loadStartedAt = Date.now()
    const startedAt = performance.now()
    const wallClock = (at: number) => loadStartedAt + (at - startedAt)
    setState({ ...INITIAL_STATE, loadStartedAt })

    const stopWatchingFrame = watchFirstFrame(video, (at) => {
      setState((prev) => ({ ...prev, firstFrameAt: wallClock(at) }))
    })
    const onLoadedMetadata = (event: Event) => {
      const manifestLoadedAt = wallClock(eventTime(event))
      setState((prev) =>
        prev.manifestLoadedAt == null ? { ...prev, manifestLoadedAt } : prev,
      )
    }

    // Native playback reports no HTTP status. On a failure, ask for the
    // manifest once more to learn whether it was refused (a private video).
    const manifestUrl = applyVideoStreamAccess(src, access)
    const onNativeError = () => {
      void fetch(manifestUrl, videoStreamRequest(jwt))
        .then((response) => (response.ok ? null : response.status))
        .catch(() => null)
        .then((status) => {
          if (cancelled) return
          setState((prev) => ({
            ...prev,
            fatalError: playbackFatalMessage(
              status ?? undefined,
              status ? PLAYBACK_LOAD_FAILED : PLAYBACK_FAILED,
            ),
            fatalStatus: status,
          }))
        })
    }

    // A DASH player this source replaces may still hold the element: see
    // `mediaReleased`.
    const released = mediaReleased(video)

    if (sourceType === 'file') {
      video.addEventListener('loadedmetadata', onLoadedMetadata)
      void released.then(() => {
        if (cancelled) return
        setState((prev) => ({
          ...prev,
          engine: 'native',
          requestedAt: wallClock(performance.now()),
        }))
        video.src = applyVideoStreamAccess(src, access)
        pushEvent({ kind: 'info', name: 'LOAD_FILE', detail: src })
      })
      return () => {
        cancelled = true
        stopWatchingFrame()
        video.removeEventListener('loadedmetadata', onLoadedMetadata)
        video.removeAttribute('src')
        video.load()
      }
    }

    void import('hls.js').then(async ({ default: HlsClass }) => {
      await released
      if (cancelled) return

      if (!HlsClass.isSupported()) {
        if (video.canPlayType('application/vnd.apple.mpegurl')) {
          video.addEventListener('error', onNativeError)
          video.addEventListener('loadedmetadata', onLoadedMetadata)
          setState((prev) => ({
            ...prev,
            engine: 'native',
            requestedAt: wallClock(performance.now()),
          }))
          video.src = manifestUrl
          pushEvent({
            kind: 'warning',
            name: 'Native HLS',
            detail:
              'Media Source Extensions are unavailable; segment requests use browser cookies only.',
          })
        } else {
          setState((prev) => ({
            ...prev,
            fatalError: 'HLS playback is not supported in this browser.',
          }))
        }
        return
      }

      hls = new HlsClass({
        ...hlsLoaderConfig(access, jwt),
        // Open at the quality this viewer can sustain rather than the lowest
        // rendition: start from the last measured bandwidth, skip the test
        // fragment on the lowest level, and never pick more pixels than the
        // player shows. Adaptive bitrate still steps down if the network lags.
        abrEwmaDefaultEstimate: startBandwidth(
          readSavedBandwidth(),
          readDownlinkMbps(),
        ),
        testBandwidth: false,
        capLevelToPlayerSize: true,
      })
      hlsRef.current = hls
      setState((prev) => ({
        ...prev,
        engine: 'hls.js',
        hlsVersion: HlsClass.version,
      }))

      const E = HlsClass.Events

      hls.on(E.MANIFEST_LOADED, (_event, data) => {
        // When its last byte arrived, as hls.js timed the request.
        const end = data.stats.loading.end
        const manifestLoadedAt = wallClock(end > 0 ? end : performance.now())
        setState((prev) =>
          prev.manifestLoadedAt == null ? { ...prev, manifestLoadedAt } : prev,
        )
      })
      hls.on(E.MANIFEST_PARSED, (_event, data) => {
        ensurePlaybackAudio(hls)
        setState((prev) => ({
          ...prev,
          levels: data.levels.map(toLevelInfo),
          audioTracks: data.audioTracks.map(toTrackInfo),
          currentAudioTrack: hls?.audioTrack ?? -1,
        }))
        pushEvent({
          kind: 'info',
          name: 'MANIFEST_PARSED',
          detail: `${data.levels.length} level(s), audio ${data.audioTracks.length}, subtitles ${data.subtitleTracks.length}`,
        })
      })
      hls.on(E.LEVEL_LOADED, (_event, data) => {
        setState((prev) => ({
          ...prev,
          levelDetails: {
            ...prev.levelDetails,
            [data.level]: toDetailsInfo(data.level, data.details),
          },
        }))
      })
      hls.on(E.LEVEL_SWITCHED, (_event, data) => {
        const level = hls?.levels[data.level]
        pushEvent({
          kind: 'info',
          name: 'LEVEL_SWITCHED',
          detail: level
            ? `#${data.level} ${level.width}×${level.height} @ ${Math.round(level.bitrate / 1000)} kbps`
            : `#${data.level}`,
        })
      })
      hls.on(E.AUDIO_TRACKS_UPDATED, (_event, data) => {
        ensurePlaybackAudio(hls)
        setState((prev) => ({
          ...prev,
          audioTracks: data.audioTracks.map(toTrackInfo),
          currentAudioTrack: hls?.audioTrack ?? prev.currentAudioTrack,
        }))
      })
      hls.on(E.AUDIO_TRACK_SWITCHED, (_event, data) => {
        setState((prev) => ({ ...prev, currentAudioTrack: data.id }))
      })
      hls.on(E.SUBTITLE_TRACKS_UPDATED, (_event, data) => {
        setState((prev) => ({
          ...prev,
          subtitleTracks: data.subtitleTracks.map(toTrackInfo),
        }))
      })
      hls.on(E.SUBTITLE_TRACK_SWITCH, (_event, data) => {
        setState((prev) => ({ ...prev, currentSubtitleTrack: data.id }))
        pushEvent({
          kind: 'info',
          name: 'SUBTITLE_TRACK_SWITCH',
          detail: data.id < 0 ? 'off' : `#${data.id}`,
        })
      })
      hls.on(E.FRAG_LOADED, (_event, data) => {
        const { frag } = data
        const loading = frag.stats.loading
        const entry: HlsFragmentInfo = {
          sn: frag.sn,
          level: frag.level,
          type: frag.type,
          start: frag.start,
          duration: frag.duration,
          bytes: frag.stats.loaded,
          loadMs: Math.max(0, loading.end - loading.start),
          firstByteMs: Math.max(0, loading.first - loading.start),
          url: frag.url,
          at: Date.now(),
        }
        setState((prev) => ({
          ...prev,
          fragments: [entry, ...prev.fragments].slice(0, MAX_FRAGMENTS),
        }))
      })
      hls.on(E.ERROR, (_event, data) => {
        pushEvent({
          kind: data.fatal ? 'error' : 'warning',
          name: data.fatal ? 'FATAL_ERROR' : 'ERROR',
          detail: describeError(data),
        })
        if (!data.fatal || !hls) return
        const fatalError = playbackFatalMessage(
          data.response?.code,
          describeError(data),
        )
        const fatalStatus = data.response?.code || null
        if (data.type === HlsClass.ErrorTypes.NETWORK_ERROR) {
          setState((prev) => ({ ...prev, fatalError, fatalStatus }))
          // Retrying cannot fix a refused or missing manifest.
          if (!fatalStatus || fatalStatus >= 500) hls.startLoad()
        } else if (data.type === HlsClass.ErrorTypes.MEDIA_ERROR) {
          hls.recoverMediaError()
        } else {
          setState((prev) => ({ ...prev, fatalError, fatalStatus }))
          hls.destroy()
          hlsRef.current = null
        }
      })

      hls.attachMedia(video)
      setState((prev) => ({
        ...prev,
        requestedAt: wallClock(performance.now()),
      }))
      hls.loadSource(applyVideoStreamAccess(src, access))
      pushEvent({ kind: 'info', name: 'LOAD_SOURCE', detail: src })
    })

    return () => {
      cancelled = true
      stopWatchingFrame()
      video.removeEventListener('loadedmetadata', onLoadedMetadata)
      video.removeEventListener('error', onNativeError)
      // Remember what this stream measured, so the next one starts there.
      if (hls && hls.bandwidthEstimate > 0) saveBandwidth(hls.bandwidthEstimate)
      hls?.destroy()
      hlsRef.current = null
      video.removeAttribute('src')
      video.load()
    }
  }, [videoRef, src, sourceType, reloadToken, pushEvent, access, jwt])

  useEffect(() => {
    if (!src) return
    const interval = window.setInterval(() => {
      const video = videoRef.current
      if (!video) return
      const hls = hlsRef.current
      const ranges = readBuffered(video)
      const current = video.currentTime
      const containing = ranges.find(([s, e]) => current >= s && current <= e)
      const quality =
        typeof video.getVideoPlaybackQuality === 'function'
          ? video.getVideoPlaybackQuality()
          : null
      const stats: PlaybackStats = {
        currentTime: current,
        duration: video.duration,
        bufferedAhead: containing ? containing[1] - current : 0,
        bufferedRanges: ranges,
        readyState: video.readyState,
        networkState: video.networkState,
        paused: video.paused,
        playbackRate: video.playbackRate,
        videoWidth: video.videoWidth,
        videoHeight: video.videoHeight,
        droppedFrames: quality?.droppedVideoFrames ?? 0,
        totalFrames: quality?.totalVideoFrames ?? 0,
        bandwidthEstimate: hls ? hls.bandwidthEstimate : null,
        currentLevel: hls ? hls.currentLevel : -1,
        loadLevel: hls ? hls.loadLevel : -1,
        nextLevel: hls ? hls.nextLevel : -1,
        autoLevelEnabled: hls ? hls.autoLevelEnabled : true,
        latency: hls && Number.isFinite(hls.latency) ? hls.latency : null,
      }
      setState((prev) => ({ ...prev, stats }))
    }, STATS_INTERVAL_MS)
    return () => window.clearInterval(interval)
  }, [videoRef, src, reloadToken])

  const setLevel = useCallback((level: number) => {
    const hls = hlsRef.current
    if (!hls) return
    hls.currentLevel = level
  }, [])

  const setSubtitleTrack = useCallback((id: number) => {
    const hls = hlsRef.current
    if (!hls) return
    hls.subtitleDisplay = id >= 0
    hls.subtitleTrack = id
  }, [])

  const setAudioTrack = useCallback((id: number) => {
    const hls = hlsRef.current
    if (!hls) return
    hls.audioTrack = id
  }, [])

  const clearEvents = useCallback(() => {
    setState((prev) => ({ ...prev, events: [], fragments: [] }))
  }, [])

  return { state, setLevel, setSubtitleTrack, setAudioTrack, clearEvents }
}

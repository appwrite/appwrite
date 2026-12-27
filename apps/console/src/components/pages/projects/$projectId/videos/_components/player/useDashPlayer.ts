import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import shaka from 'shaka-player'
import {
  describeDashFailure,
  describeShakaErrorDetail,
  fairPlayPlayerConfig,
  type DrmFailure,
} from '@/lib/videos/drm-playback'
import { playbackFatalMessage } from '@/lib/videos/embed-player-errors'
import { watchFirstFrame } from '@/lib/videos/first-frame'
import { mediaReleased, releaseMediaAfter } from '@/lib/videos/media-release'
import {
  applyVideoStreamAccess,
  videoStreamRequest,
  type VideoStreamAccess,
} from '@/lib/videos/video-stream-access'

const MAX_EVENTS = 200
const MAX_FRAGMENTS = 300
const STATS_INTERVAL_MS = 500

/**
 * Manifests reference absolute `/v1/videos/...` paths carrying only `?project=`.
 * Console sessions need admin mode (the console user is not in the file's read
 * roles), so every playlist, segment, and init request is rewritten here.
 */
/** @deprecated Use `applyVideoStreamAccess(url, 'console')` from `@/lib/videos/video-stream-access`. */
export function withConsoleVideoAccess(url: string): string {
  return applyVideoStreamAccess(url, 'console')
}

export type StreamVariantInfo = {
  index: number
  trackId: number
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

export type StreamLevelDetailsInfo = {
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

export type StreamSegmentMediaKind = 'video' | 'audio' | 'unknown'

export type StreamSegmentInfo = {
  sn: number | string
  level: number
  type: string
  mediaKind: StreamSegmentMediaKind
  start: number
  duration: number
  bytes: number
  loadMs: number
  firstByteMs: number
  url: string
  at: number
}

export type StreamEventEntry = {
  at: number
  kind: 'info' | 'warning' | 'error'
  name: string
  detail?: string
}

export type StreamTrackInfo = {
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

export type StreamPlayerState = {
  engine: 'shaka' | 'hls.js' | 'native' | null
  playerVersion: string | null
  levels: StreamVariantInfo[]
  levelDetails: Record<number, StreamLevelDetailsInfo>
  audioTracks: StreamTrackInfo[]
  subtitleTracks: StreamTrackInfo[]
  currentAudioTrack: number
  currentSubtitleTrack: number
  fragments: StreamSegmentInfo[]
  events: StreamEventEntry[]
  stats: PlaybackStats | null
  fatalError: string | null
  /** HTTP status of the request that failed playback, when known. */
  fatalStatus: number | null
  loadStartedAt: number | null
  /** When the stream itself was first requested, after the player library loaded. */
  requestedAt: number | null
  /**
   * When the manifest's last byte arrived. Native playback cannot see the
   * manifest, so `loadedmetadata` stands in for it there.
   */
  manifestLoadedAt: number | null
  /** When the first frame was ready to show (see `watchFirstFrame`). */
  firstFrameAt: number | null
  /** The DRM session of a protected stream, once its license arrived. */
  drm: StreamDrmInfo | null
  /** Why a protected stream failed, in the player's own words. */
  fatalDrm: DrmFailure | null
}

export type StreamDrmInfo = {
  /** The key system in use, like `com.widevine.alpha`. */
  keySystem: string
  /** `cenc` or `cbcs`, when the manifest named it. */
  scheme: string | null
  /** Seconds spent on license requests. */
  licenseTime: number | null
}

const INITIAL_STATE: StreamPlayerState = {
  engine: null,
  playerVersion: null,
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
  drm: null,
  fatalDrm: null,
}

function readBuffered(video: HTMLVideoElement): Array<[number, number]> {
  const ranges: Array<[number, number]> = []
  for (let i = 0; i < video.buffered.length; i++) {
    ranges.push([video.buffered.start(i), video.buffered.end(i)])
  }
  return ranges
}

export function inferSegmentMediaKindForUrl(
  url: string,
  contextType: unknown,
): StreamSegmentMediaKind {
  if (typeof contextType === 'string') {
    const type = contextType.toLowerCase()
    if (type.includes('audio')) return 'audio'
    if (type.includes('video')) return 'video'
  }
  const lower = url.toLowerCase()
  if (
    /(^|[/_-])audio([/_-]|$)|type=audio|audio_\d|audio-\d|aud\.|\.aac|\.mp4a/.test(
      lower,
    )
  ) {
    return 'audio'
  }
  if (
    /(^|[/_-])video([/_-]|$)|type=video|video_\d|video-\d|\.m4v|\.avc/.test(
      lower,
    )
  ) {
    return 'video'
  }
  return 'unknown'
}

function describeShakaError(error: shaka.util.Error): string {
  return describeShakaErrorDetail(error)
}

/** The request filter rewrites only the API's own http(s) URLs. */
const isHttpUri = (uri: string) =>
  uri.startsWith('https://') || uri.startsWith('http://')

function variantTracks(player: shaka.Player): shaka.extern.Track[] {
  return player.getVariantTracks().filter((t) => t.type === 'variant')
}

/**
 * The rung of the quality ladder a variant plays.
 *
 * Shaka pairs every video rendition with every audio rendition of every audio
 * track, so two renditions with two audio tracks are eight variants on a
 * ladder of two. Quality is the video rendition. An audio-only stream has no
 * video, and its ladder is the audio renditions.
 */
function rungOf(track: shaka.extern.Track): number | null {
  return track.videoId ?? track.audioId
}

/** One level per rung, at the rung's own bitrate whatever audio it is paired with. */
function buildLevels(tracks: shaka.extern.Track[]): StreamVariantInfo[] {
  const rungs = new Map<number, shaka.extern.Track>()
  for (const track of tracks) {
    const rung = rungOf(track)
    if (rung != null && !rungs.has(rung)) rungs.set(rung, track)
  }
  const bitrate = (track: shaka.extern.Track) =>
    track.videoBandwidth ?? track.bandwidth
  const sorted = [...rungs].sort(([, a], [, b]) => bitrate(b) - bitrate(a))
  return sorted.map(([rung, track], index) => ({
    index,
    trackId: rung,
    width: track.width ?? 0,
    height: track.height ?? 0,
    bitrate: bitrate(track),
    averageBitrate: bitrate(track),
    frameRate: track.frameRate ?? 0,
    videoCodec: track.videoCodec ?? undefined,
    audioCodec: track.audioCodec ?? undefined,
    name: track.videoLabel ?? `Variant ${index}`,
    url: '',
  }))
}

function levelIndexForTrack(
  levels: StreamVariantInfo[],
  track: shaka.extern.Track | undefined,
): number {
  if (!track) return -1
  return levels.findIndex((l) => l.trackId === rungOf(track))
}

/**
 * Shaka's audio tracks carry no id. Their place in the list does not change
 * while a manifest is loaded, so it is the id `setAudioTrack` is given back.
 */
function buildAudioTracks(
  tracks: shaka.extern.AudioTrack[],
): StreamTrackInfo[] {
  return tracks.map((track, id) => ({
    id,
    name: track.label || track.originalLanguage || `Track ${id}`,
    lang: track.originalLanguage ?? undefined,
    default: track.primary,
  }))
}

/**
 * What Shaka plays: a DASH manifest, or a protected video's CMAF HLS playlist
 * with FairPlay, which needs its license and certificate URLs.
 */
export type DashPlayerSource =
  | { url: string; type: 'dash' }
  | {
      url: string
      type: 'fairplay'
      licenseUrl: string
      certificateUrl: string
    }

/**
 * Attach a DASH manifest, or CMAF's HLS playlist with FairPlay, with Shaka
 * Player and collect stream debug telemetry.
 */
export function useDashPlayer(
  videoRef: RefObject<HTMLVideoElement | null>,
  source: DashPlayerSource | null,
  reloadToken: number,
  access: VideoStreamAccess = 'console',
  jwt: string | null = null,
) {
  const src = source?.url ?? null
  const sourceType = source?.type ?? null
  const licenseUrl = source?.type === 'fairplay' ? source.licenseUrl : null
  const certificateUrl =
    source?.type === 'fairplay' ? source.certificateUrl : null
  const playerRef = useRef<shaka.Player | null>(null)
  const levelsRef = useRef<StreamVariantInfo[]>([])
  const segmentCounterRef = useRef(0)
  const [state, setState] = useState<StreamPlayerState>(INITIAL_STATE)

  const pushEvent = useCallback((entry: Omit<StreamEventEntry, 'at'>) => {
    setState((prev) => ({
      ...prev,
      events: [{ ...entry, at: Date.now() }, ...prev.events].slice(
        0,
        MAX_EVENTS,
      ),
    }))
  }, [])

  const syncTracks = useCallback((player: shaka.Player) => {
    const levels = buildLevels(variantTracks(player))
    levelsRef.current = levels

    const audioTracks = player.getAudioTracks()
    const textTracks = player.getTextTracks()
    const activeText = textTracks.find((t) => t.active)

    setState((prev) => ({
      ...prev,
      levels,
      audioTracks: buildAudioTracks(audioTracks),
      currentAudioTrack: audioTracks.findIndex((t) => t.active),
      subtitleTracks: textTracks.map((t) => ({
        id: t.id,
        name: t.label || t.language || `Track ${t.id}`,
        lang: t.language,
        default: t.primary,
      })),
      currentSubtitleTrack: activeText?.id ?? -1,
    }))
  }, [])

  useEffect(() => {
    const video = videoRef.current
    if (!video || !src) {
      setState(INITIAL_STATE)
      return
    }

    let cancelled = false
    let player: shaka.Player | null = null
    segmentCounterRef.current = 0
    // Startup is timed on the monotonic clock the browser stamps its events
    // with, and kept as wall-clock times counted from `loadStartedAt`, so the
    // gaps between milestones stay exact.
    const loadStartedAt = Date.now()
    const startedAt = performance.now()
    const wallClock = (at: number) => loadStartedAt + (at - startedAt)
    setState({ ...INITIAL_STATE, loadStartedAt })

    if (sourceType !== 'dash' && sourceType !== 'fairplay') return
    const fairPlay =
      sourceType === 'fairplay' && licenseUrl && certificateUrl
        ? { licenseUrl, certificateUrl }
        : null

    const stopWatchingFrame = watchFirstFrame(video, (at) => {
      setState((prev) => ({ ...prev, firstFrameAt: wallClock(at) }))
    })

    shaka.polyfill.installAll()

    if (!shaka.Player.isBrowserSupported()) {
      setState((prev) => ({
        ...prev,
        fatalError: 'Adaptive streaming is not supported in this browser.',
      }))
      return stopWatchingFrame
    }

    const audience = access === 'console' ? 'console' : 'end-user'

    /**
     * A critical failure. DRM failures keep the player's own words, and the
     * first one wins: a license failure also fails the load that waited on it.
     */
    const failWith = (
      error: shaka.util.Error,
      { load = false }: { load?: boolean } = {},
    ) => {
      const drm = describeDashFailure(error, audience, {
        fairPlay: Boolean(fairPlay),
      })
      if (drm && !drm.refusal) {
        setState((prev) =>
          prev.fatalDrm
            ? prev
            : {
                ...prev,
                fatalError: drm.message,
                fatalStatus: null,
                fatalDrm: drm,
              },
        )
        return
      }
      const status = drm?.refusal
        ? drm.status
        : typeof error.data?.[1] === 'number'
          ? (error.data[1] as number)
          : null
      const detail = describeShakaError(error)
      setState((prev) =>
        prev.fatalDrm
          ? prev
          : {
              ...prev,
              fatalError: load
                ? detail
                : playbackFatalMessage(status ?? undefined, detail),
              fatalStatus: status,
            },
      )
    }

    /** The key system in use, once a license opened the stream. */
    const readDrm = (player: shaka.Player) => {
      const keySystem = player.keySystem()
      if (!keySystem) return
      const scheme = player.drmInfo()?.encryptionScheme ?? null
      const licenseTime = player.getStats().licenseTime
      setState((prev) => ({
        ...prev,
        drm: {
          keySystem,
          scheme,
          licenseTime: Number.isFinite(licenseTime) ? licenseTime : null,
        },
      }))
    }

    // The element may still be held by the player this one replaces: see
    // `mediaReleased`.
    const start = () => {
      if (cancelled) return
      const created = new shaka.Player(video)
      player = created
      playerRef.current = created
      setState((prev) => ({
        ...prev,
        engine: 'shaka',
        playerVersion: shaka.Player.version,
      }))

      const net = created.getNetworkingEngine()
      const RequestType = shaka.net.NetworkingEngine.RequestType

      // Every request carries the viewer's access, license requests included:
      // the license routes check read access like the segments do.
      const { credentials, headers } = videoStreamRequest(jwt)
      net?.registerRequestFilter((type, request) => {
        request.uris = request.uris.map((uri) =>
          isHttpUri(uri) ? applyVideoStreamAccess(uri, access) : uri,
        )
        request.allowCrossSiteCredentials = credentials === 'include'
        Object.assign(request.headers, headers)
        if (type === RequestType.LICENSE) {
          pushEvent({
            kind: 'info',
            name: 'LICENSE_REQUEST',
            detail: request.uris[0],
          })
        }
      })

      net?.registerResponseFilter((type, response, context) => {
        if (type === RequestType.LICENSE) {
          pushEvent({
            kind: 'info',
            name: 'LICENSE_RESPONSE',
            detail: `${response.status ?? ''} ${response.uri}`.trim(),
          })
          return
        }
        // Shaka filters a response once all of it has arrived. A `HEAD` request
        // only sniffs the manifest's type.
        if (
          type === RequestType.MANIFEST &&
          response.originalRequest.method !== 'HEAD'
        ) {
          const manifestLoadedAt = wallClock(performance.now())
          setState((prev) =>
            prev.manifestLoadedAt == null
              ? { ...prev, manifestLoadedAt }
              : prev,
          )
          return
        }
        if (type !== RequestType.SEGMENT) return
        // CMAF segments are served as `video/iso.segment`, the registered type
        // of ISO BMFF segments, which no browser's Media Source accepts. Shaka's
        // HLS parser takes the type of a segment URL without an extension from
        // its response, so it is named as the MP4 it is: without that, FairPlay
        // on CMAF's HLS playlist fails before it starts.
        const contentType = response.headers['content-type']
        if (contentType?.toLowerCase().startsWith('video/iso.segment')) {
          response.headers['content-type'] = 'video/mp4'
        }
        const bytes =
          response.data instanceof ArrayBuffer
            ? response.data.byteLength
            : response.data.byteLength
        const segment = context?.segment
        const start = segment?.getStartTime() ?? 0
        const duration =
          segment != null ? segment.getEndTime() - segment.getStartTime() : 0
        const active = variantTracks(created).find((t) => t.active)
        const levelIdx = levelIndexForTrack(levelsRef.current, active)
        segmentCounterRef.current += 1
        const entry: StreamSegmentInfo = {
          sn: segmentCounterRef.current,
          level: levelIdx,
          type: String(context?.type ?? 'segment'),
          mediaKind: inferSegmentMediaKindForUrl(response.uri, context?.type),
          start,
          duration,
          bytes,
          loadMs: response.timeMs ?? 0,
          firstByteMs: response.originalRequest.timeToFirstByte ?? 0,
          url: response.uri,
          at: Date.now(),
        }
        setState((prev) => ({
          ...prev,
          fragments: [entry, ...prev.fragments].slice(0, MAX_FRAGMENTS),
        }))
      })

      created.addEventListener('error', (event) => {
        const error = (event as unknown as { detail: shaka.util.Error }).detail
        const detail = describeShakaError(error)
        pushEvent({
          kind:
            error.severity === shaka.util.Error.Severity.CRITICAL
              ? 'error'
              : 'warning',
          name: 'PLAYER_ERROR',
          detail,
        })
        if (error.severity === shaka.util.Error.Severity.CRITICAL) {
          failWith(error)
        }
      })

      // License requests, renewals and expiry, for the inspector.
      created.addEventListener('drmsessionupdate', () => {
        pushEvent({ kind: 'info', name: 'LICENSE_UPDATED' })
        readDrm(created)
      })
      created.addEventListener('expirationupdated', () => {
        const expiration = created.getExpiration()
        pushEvent({
          kind: 'info',
          name: 'LICENSE_EXPIRATION',
          detail: Number.isFinite(expiration)
            ? new Date(expiration).toISOString()
            : 'none',
        })
      })

      created.addEventListener('adaptation', () => {
        const active = variantTracks(created).find((t) => t.active)
        pushEvent({
          kind: 'info',
          name: 'ADAPTATION',
          detail: active
            ? `#${levelIndexForTrack(levelsRef.current, active)} ${active.width}×${active.height} @ ${Math.round(active.bandwidth / 1000)} kbps`
            : undefined,
        })
        syncTracks(created)
      })

      created.addEventListener('trackschanged', () => {
        syncTracks(created)
      })

      // A switch the viewer asked for, such as another audio track.
      created.addEventListener('variantchanged', () => {
        syncTracks(created)
      })

      // FairPlay plays CMAF's HLS playlist, which names no license server: the
      // request filter above adds the viewer's access to both URLs.
      if (fairPlay) created.configure(fairPlayPlayerConfig(fairPlay))

      const manifestUrl = applyVideoStreamAccess(src, access)
      pushEvent({ kind: 'info', name: 'LOAD_SOURCE', detail: manifestUrl })

      setState((prev) => ({
        ...prev,
        requestedAt: wallClock(performance.now()),
      }))
      void created
        .load(manifestUrl, null, fairPlay ? 'application/x-mpegurl' : undefined)
        .then(() => {
          if (cancelled) return
          syncTracks(created)
          readDrm(created)
          const variants = variantTracks(created)
          pushEvent({
            kind: 'info',
            name: 'MANIFEST_LOADED',
            detail: `${variants.length} variant(s), ${created.getTextTracks().length} text track(s)`,
          })
        })
        .catch((err: shaka.util.Error | Error) => {
          if (cancelled) return
          const detail =
            err instanceof Error ? err.message : describeShakaError(err)
          if (err instanceof Error) {
            setState((prev) =>
              prev.fatalDrm
                ? prev
                : { ...prev, fatalError: detail, fatalStatus: null },
            )
          } else {
            failWith(err, { load: true })
          }
          pushEvent({ kind: 'error', name: 'LOAD_FAILED', detail })
        })
    }
    void mediaReleased(video).then(start)

    return () => {
      cancelled = true
      stopWatchingFrame()
      if (player) releaseMediaAfter(video, player.destroy())
      playerRef.current = null
      levelsRef.current = []
      video.removeAttribute('src')
      video.load()
    }
  }, [
    videoRef,
    src,
    sourceType,
    licenseUrl,
    certificateUrl,
    reloadToken,
    pushEvent,
    syncTracks,
    access,
    jwt,
  ])

  useEffect(() => {
    if (!src) return
    const interval = window.setInterval(() => {
      const video = videoRef.current
      if (!video) return
      const player = playerRef.current
      const ranges = readBuffered(video)
      const current = video.currentTime
      const containing = ranges.find(([s, e]) => current >= s && current <= e)
      const quality =
        typeof video.getVideoPlaybackQuality === 'function'
          ? video.getVideoPlaybackQuality()
          : null

      let bandwidthEstimate: number | null = null
      let currentLevel = -1
      let autoLevelEnabled = true
      let latency: number | null = null
      let droppedFrames = quality?.droppedVideoFrames ?? 0
      let totalFrames =
        (quality?.totalVideoFrames ?? 0) + (quality?.droppedVideoFrames ?? 0)

      if (player) {
        const stats = player.getStats()
        bandwidthEstimate =
          stats.estimatedBandwidth || stats.streamBandwidth || null
        droppedFrames = stats.droppedFrames
        totalFrames = stats.decodedFrames + stats.droppedFrames
        latency = Number.isFinite(stats.liveLatency) ? stats.liveLatency : null
        const abrEnabled = player.getConfiguration().abr.enabled
        autoLevelEnabled = abrEnabled
        const active = variantTracks(player).find((t) => t.active)
        currentLevel = levelIndexForTrack(levelsRef.current, active)
      }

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
        droppedFrames,
        totalFrames,
        bandwidthEstimate,
        currentLevel,
        loadLevel: -1,
        nextLevel: -1,
        autoLevelEnabled,
        latency,
      }
      setState((prev) => ({ ...prev, stats }))
    }, STATS_INTERVAL_MS)
    return () => window.clearInterval(interval)
  }, [videoRef, src, reloadToken])

  const setLevel = useCallback(
    (level: number) => {
      const player = playerRef.current
      if (!player) return
      if (level < 0) {
        player.configure({ abr: { enabled: true } })
        pushEvent({ kind: 'info', name: 'ABR_ENABLED', detail: 'auto' })
        return
      }
      const variant = levelsRef.current.find((l) => l.index === level)
      if (!variant) return
      // The rung with the audio that is playing, so the audio track stays. An
      // audio-only rung is a single variant.
      const tracks = variantTracks(player)
      const playing = tracks.find((t) => t.active)
      const rung = tracks.filter((t) => rungOf(t) === variant.trackId)
      const track = rung.find((t) => t.audioId === playing?.audioId) ?? rung[0]
      if (!track) return
      player.configure({ abr: { enabled: false } })
      player.selectVariantTrack(track, true)
      pushEvent({
        kind: 'info',
        name: 'VARIANT_LOCKED',
        detail: `#${level}`,
      })
    },
    [pushEvent],
  )

  const setSubtitleTrack = useCallback((id: number) => {
    const player = playerRef.current
    if (!player) return
    if (id < 0) {
      player.setTextTrackVisibility(false)
      setState((prev) => ({ ...prev, currentSubtitleTrack: -1 }))
      return
    }
    const track = player.getTextTracks().find((t) => t.id === id)
    if (!track) return
    player.selectTextTrack(track)
    player.setTextTrackVisibility(true)
    setState((prev) => ({ ...prev, currentSubtitleTrack: id }))
  }, [])

  const setAudioTrack = useCallback((id: number) => {
    const player = playerRef.current
    const track = player?.getAudioTracks()[id]
    if (!player || !track) return
    player.selectAudioTrack(track)
  }, [])

  const clearEvents = useCallback(() => {
    setState((prev) => ({ ...prev, events: [], fragments: [] }))
    segmentCounterRef.current = 0
  }, [])

  return { state, setLevel, setSubtitleTrack, setAudioTrack, clearEvents }
}

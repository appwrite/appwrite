import {
  describeVideoDrmErrorType,
  type VideoDrmErrorAction,
} from './drm-errors'
import type { VideoDrmSystem } from './drm'

/**
 * Playing a protected video: what the browser can decrypt, which output to
 * play, and what to say when it cannot.
 *
 * A protected video plays through its DASH manifests with Shaka: `cmaf`
 * (`cbcs`) or `dash` (`cenc`). Their `ContentProtection` elements name every
 * system the project can license with its license URL, so the player needs no
 * DRM configuration of its own. The CMAF HLS playlists only signal FairPlay,
 * which this player does not support yet.
 */

export type ProtectedOutput = 'cmaf' | 'dash'

export type DrmScheme = 'cenc' | 'cbcs'

/** True when the browser said it decrypts the scheme, false when it refused, null when it did not say. */
export type DrmSchemeSupport = Record<DrmScheme, boolean | null>

export type DrmSupport = {
  /** EME runs only in a secure context (HTTPS, or localhost). */
  secure: boolean
  /** The browser has EME at all. */
  eme: boolean
  /** The page may use EME: a cross-origin iframe needs `allow="encrypted-media"`. */
  allowed: boolean
  systems: Partial<Record<VideoDrmSystem, DrmSchemeSupport>>
}

/** Key system IDs per DRM system, the preferred one first. */
export const KEY_SYSTEM_IDS: Record<VideoDrmSystem, string[]> = {
  widevine: ['com.widevine.alpha'],
  playready: [
    'com.microsoft.playready.recommendation',
    'com.microsoft.playready',
  ],
  clearkey: ['org.w3.clearkey'],
  fairplay: ['com.apple.fps', 'com.apple.fps.1_0'],
}

const SCHEME_OF: Record<ProtectedOutput, DrmScheme> = {
  cmaf: 'cbcs',
  dash: 'cenc',
}

export function protectedOutputScheme(output: ProtectedOutput): DrmScheme {
  return SCHEME_OF[output]
}

/** The MIME type a key system is probed with, for a rendition codec. */
export function drmCodecMime(codec: string | null | undefined): string {
  switch (codec) {
    case 'hevc':
      return 'video/mp4; codecs="hvc1.1.6.L93.B0"'
    case 'vp9':
      return 'video/mp4; codecs="vp09.00.10.08"'
    default:
      return 'video/mp4; codecs="avc1.42E01E"'
  }
}

/** The codec the manifest serves first: H.264 when any rendition has it. */
export function servedCodec(
  renditions: Array<{ codec?: string | null; status?: string }>,
): string | null {
  const ready = renditions.filter((rendition) => rendition.status === 'ready')
  if (ready.some((rendition) => rendition.codec === 'h264')) return 'h264'
  return ready[0]?.codec ?? null
}

type Navigatorish = {
  requestMediaKeySystemAccess?: (
    keySystem: string,
    configs: MediaKeySystemConfiguration[],
  ) => Promise<MediaKeySystemAccess>
  vendor?: string
}

/**
 * Safari answers for Clear Key but never plays it (WebKit bug 231006), so it is
 * not offered there.
 */
export function isWebKitVendor(nav: Navigatorish): boolean {
  return (nav.vendor ?? '').startsWith('Apple')
}

/** Whether `keySystem` decrypts `scheme` for `mime`: the browser echoes the scheme it accepts. */
export async function probeKeySystemScheme(
  nav: Navigatorish,
  keySystem: string,
  scheme: DrmScheme,
  mime: string,
): Promise<boolean | null> {
  if (!nav.requestMediaKeySystemAccess) return false
  try {
    const access = await nav.requestMediaKeySystemAccess(keySystem, [
      {
        initDataTypes: ['cenc', 'keyids', 'sinf', 'skd'],
        videoCapabilities: [
          {
            contentType: mime,
            encryptionScheme: scheme,
          } as MediaKeySystemMediaCapability,
        ],
      },
    ])
    const granted = access.getConfiguration().videoCapabilities?.[0] as
      | (MediaKeySystemMediaCapability & { encryptionScheme?: string | null })
      | undefined
    const echoed = granted?.encryptionScheme
    if (echoed === scheme) return true
    // An older browser drops the field it does not know: it may still decrypt.
    if (echoed == null) return null
    return false
  } catch {
    return false
  }
}

/** What this browser can decrypt, for renditions of `codec`. */
export async function probeDrmSupport(
  codec: string | null,
  env: {
    nav?: Navigatorish
    secure?: boolean
    allowed?: boolean
  } = {},
): Promise<DrmSupport> {
  const nav: Navigatorish =
    env.nav ?? (typeof navigator === 'undefined' ? {} : navigator)
  const secure =
    env.secure ??
    (typeof window === 'undefined' ? false : window.isSecureContext)
  const policy =
    typeof document === 'undefined'
      ? undefined
      : (
          document as Document & {
            featurePolicy?: { allowsFeature: (feature: string) => boolean }
          }
        ).featurePolicy
  const allowed =
    env.allowed ?? policy?.allowsFeature('encrypted-media') ?? true
  const eme = typeof nav.requestMediaKeySystemAccess === 'function'
  const support: DrmSupport = { secure, eme, allowed, systems: {} }
  if (!secure || !eme || !allowed) return support

  const mime = drmCodecMime(codec)
  const systems: VideoDrmSystem[] = [
    'widevine',
    'playready',
    'clearkey',
    'fairplay',
  ]
  await Promise.all(
    systems.map(async (system) => {
      if (system === 'clearkey' && isWebKitVendor(nav)) return
      for (const id of KEY_SYSTEM_IDS[system]) {
        const [cenc, cbcs] = await Promise.all([
          system === 'fairplay'
            ? Promise.resolve(false)
            : probeKeySystemScheme(nav, id, 'cenc', mime),
          probeKeySystemScheme(nav, id, 'cbcs', mime),
        ])
        if (cenc !== false || cbcs !== false) {
          support.systems[system] = { cenc, cbcs }
          return
        }
      }
    }),
  )
  return support
}

/** A key system ID as people know it, like `Widevine` for `com.widevine.alpha`. */
export function keySystemName(id: string | null | undefined): string | null {
  if (!id) return null
  if (id.startsWith('com.widevine')) return 'Widevine'
  if (id.startsWith('com.microsoft.playready')) return 'PlayReady'
  if (id.startsWith('org.w3.clearkey')) return 'Clear Key'
  if (id.startsWith('com.apple.fps')) return 'FairPlay'
  return null
}

/** The systems this player can use for a scheme: every one but FairPlay. */
const PLAYER_SYSTEMS: VideoDrmSystem[] = ['widevine', 'playready', 'clearkey']

function schemeAnswer(support: DrmSupport, scheme: DrmScheme): boolean | null {
  const answers = PLAYER_SYSTEMS.map(
    (system) => support.systems[system]?.[scheme],
  )
  if (answers.some((answer) => answer === true)) return true
  if (answers.some((answer) => answer === null)) return null
  return false
}

export type DrmBlockReason =
  | 'insecure'
  | 'unsupported'
  | 'fairplay-only'
  | 'embed-policy'

export type ProtectedPlayback =
  | { kind: 'play'; output: ProtectedOutput }
  | { kind: 'blocked'; reason: DrmBlockReason }

/**
 * The output to play a protected video in, or why it cannot play here. A saved
 * choice is kept when the browser decrypts it; otherwise CMAF, then DASH.
 */
export function resolveProtectedPlayback(
  ready: Record<ProtectedOutput, unknown[]>,
  support: DrmSupport,
  saved?: string | null,
): ProtectedPlayback {
  if (!support.secure) return { kind: 'blocked', reason: 'insecure' }
  if (!support.allowed) return { kind: 'blocked', reason: 'embed-policy' }
  if (!support.eme) return { kind: 'blocked', reason: 'unsupported' }

  const candidates: ProtectedOutput[] = []
  if (saved === 'cmaf' || saved === 'dash') candidates.push(saved)
  for (const output of ['cmaf', 'dash'] as const) {
    if (!candidates.includes(output)) candidates.push(output)
  }
  const available = candidates.filter((output) => ready[output].length > 0)

  const decrypts = available.find(
    (output) => schemeAnswer(support, SCHEME_OF[output]) === true,
  )
  if (decrypts) return { kind: 'play', output: decrypts }
  // The browser did not say: let Shaka try.
  const unknown = available.find(
    (output) => schemeAnswer(support, SCHEME_OF[output]) === null,
  )
  if (unknown) return { kind: 'play', output: unknown }

  const fairplay = support.systems.fairplay
  if (fairplay && fairplay.cbcs !== false) {
    return { kind: 'blocked', reason: 'fairplay-only' }
  }
  return { kind: 'blocked', reason: 'unsupported' }
}

/** Whether a protected output can be decrypted here, for the output menu. */
export function protectedOutputDecryptable(
  support: DrmSupport | null,
  output: ProtectedOutput,
): boolean {
  if (!support) return true
  return schemeAnswer(support, SCHEME_OF[output]) !== false
}

export const DRM_BLOCKED_COPY: Record<
  DrmBlockReason,
  { title: string; message: string }
> = {
  insecure: {
    title: 'Protected playback needs a secure connection',
    message: 'Browsers play protected videos only on HTTPS pages.',
  },
  unsupported: {
    title: 'This browser cannot play protected videos',
    message:
      'Use a recent Chrome, Edge or Firefox, and check that protected content is allowed in its settings.',
  },
  'fairplay-only': {
    title: 'Protected playback in Safari is coming',
    message:
      'Safari and Apple devices play protected videos with FairPlay, which this player does not support yet. Watch in Chrome, Edge or Firefox.',
  },
  'embed-policy': {
    title: 'The page embedding this player blocks protected playback',
    message: 'Its iframe needs allow="encrypted-media".',
  },
}

/** A playback failure the player explains in its own words. */
export type DrmFailure = {
  message: string
  /** The API error type, when the response named one. */
  type: string | null
  /** HTTP status of the failed request, when there was one. */
  status: number | null
  action: VideoDrmErrorAction
  /** True when the request was refused for permissions: the existing refusal screens apply. */
  refusal: boolean
}

type ShakaErrorLike = {
  code?: number
  data?: unknown[]
}

const CODE = {
  BAD_HTTP_STATUS: 1001,
  HTTP_ERROR: 1002,
  TIMEOUT: 1003,
  RESTRICTIONS_CANNOT_BE_MET: 4012,
  REQUESTED_KEY_SYSTEM_CONFIG_UNAVAILABLE: 6001,
  FAILED_TO_CREATE_CDM: 6002,
  FAILED_TO_ATTACH_TO_VIDEO: 6003,
  FAILED_TO_CREATE_SESSION: 6005,
  FAILED_TO_GENERATE_LICENSE_REQUEST: 6006,
  LICENSE_REQUEST_FAILED: 6007,
  LICENSE_RESPONSE_REJECTED: 6008,
  ENCRYPTED_CONTENT_WITHOUT_DRM_INFO: 6010,
  NO_LICENSE_SERVER_GIVEN: 6012,
  EXPIRED: 6014,
  MISSING_EME_SUPPORT: 6020,
} as const

const MANIFEST_REQUEST = 0
const LICENSE_REQUEST = 2

export const DRM_FAILURE_COPY = {
  unreachable:
    'The license server could not be reached. Check your connection and try again.',
  noSystem:
    'This browser has none of the DRM systems this project licenses. Watch in another browser, or enable another provider.',
  cdm: 'The browser could not start its DRM module. Check that protected content is allowed in its settings, then try again.',
  rejected:
    'The browser could not use the license for this video. The provider may use another key or test environment.',
  expired: 'The license for this video expired. Try again to get a new one.',
  restricted:
    'The license does not allow playback on this display. Disconnect external displays, then try again.',
  insecure: DRM_BLOCKED_COPY.insecure.message,
  failed: 'Playback failed. Try again.',
} as const

function readType(text: unknown): string | null {
  if (typeof text !== 'string' || !text.trim().startsWith('{')) return null
  try {
    const parsed = JSON.parse(text) as { type?: unknown }
    return typeof parsed.type === 'string' ? parsed.type : null
  } catch {
    return null
  }
}

function isShakaError(value: unknown): value is ShakaErrorLike {
  return typeof value === 'object' && value !== null && 'code' in value
}

/**
 * The player's own words for a Shaka failure that DRM explains, or null when
 * the existing handling applies. `audience` hides provider details from a
 * viewer who is not a project member.
 */
export function describeDashFailure(
  error: ShakaErrorLike,
  audience: 'console' | 'end-user',
): DrmFailure | null {
  const plain = (
    message: string,
    action: VideoDrmErrorAction = null,
  ): DrmFailure => ({
    message,
    type: null,
    status: null,
    action,
    refusal: false,
  })

  // A failed request: a license request wraps the network error in 6007.
  const license = error.code === CODE.LICENSE_REQUEST_FAILED
  const network =
    license && isShakaError(error.data?.[0]) ? error.data?.[0] : error
  if (
    isShakaError(network) &&
    (network.code === CODE.BAD_HTTP_STATUS ||
      network.code === CODE.HTTP_ERROR ||
      network.code === CODE.TIMEOUT)
  ) {
    const data = network.data ?? []
    const requestType = data[4]
    const isLicense = license || requestType === LICENSE_REQUEST
    if (network.code !== CODE.BAD_HTTP_STATUS) {
      return isLicense ? plain(DRM_FAILURE_COPY.unreachable) : null
    }
    const status = typeof data[1] === 'number' ? data[1] : null
    const type = readType(data[2])
    const described = describeVideoDrmErrorType(type, { license: isLicense })
    if (!isLicense && !(requestType === MANIFEST_REQUEST && described))
      return null
    if (described) {
      // A viewer who is not a member learns nothing about the provider.
      const hidden =
        audience === 'end-user' &&
        (described.action === 'providers' || type === 'video_license_not_valid')
      return {
        message: hidden ? DRM_FAILURE_COPY.failed : described.message,
        type,
        status,
        action: hidden ? null : described.action,
        refusal: false,
      }
    }
    // Refused for permissions: the existing screens say why.
    if (status === 401 || status === 403 || status === 404) {
      return { message: '', type, status, action: null, refusal: true }
    }
    return isLicense
      ? { ...plain(DRM_FAILURE_COPY.failed), type, status }
      : null
  }

  switch (error.code) {
    case CODE.REQUESTED_KEY_SYSTEM_CONFIG_UNAVAILABLE:
    case CODE.NO_LICENSE_SERVER_GIVEN:
    case CODE.ENCRYPTED_CONTENT_WITHOUT_DRM_INFO:
      return plain(
        DRM_FAILURE_COPY.noSystem,
        audience === 'console' ? 'providers' : null,
      )
    case CODE.MISSING_EME_SUPPORT:
      return plain(DRM_FAILURE_COPY.insecure)
    case CODE.FAILED_TO_CREATE_CDM:
    case CODE.FAILED_TO_ATTACH_TO_VIDEO:
    case CODE.FAILED_TO_CREATE_SESSION:
    case CODE.FAILED_TO_GENERATE_LICENSE_REQUEST:
      return plain(DRM_FAILURE_COPY.cdm)
    case CODE.LICENSE_RESPONSE_REJECTED:
      return plain(
        DRM_FAILURE_COPY.rejected,
        audience === 'console' ? 'providers' : null,
      )
    case CODE.EXPIRED:
      return plain(DRM_FAILURE_COPY.expired)
    case CODE.RESTRICTIONS_CANNOT_BE_MET:
      return plain(DRM_FAILURE_COPY.restricted)
    default:
      return null
  }
}

/** Readable detail of a Shaka error for the event log, with a failed request's status and type. */
export function describeShakaErrorDetail(
  error: ShakaErrorLike & { category?: number },
): string {
  const parts: Array<string | number> = []
  if (error.category != null) parts.push(error.category)
  if (error.code != null) parts.push(error.code)
  const nested =
    error.code === CODE.LICENSE_REQUEST_FAILED ? error.data?.[0] : error
  if (isShakaError(nested) && nested.code === CODE.BAD_HTTP_STATUS) {
    const data = nested.data ?? []
    parts.push(`HTTP ${String(data[1])}`)
    const type = readType(data[2])
    if (type) parts.push(type)
    if (typeof data[0] === 'string') parts.push(data[0])
  } else if (error.data?.length) {
    const first = error.data[0]
    parts.push(typeof first === 'string' ? first : String(first))
  }
  return parts.join(' / ')
}

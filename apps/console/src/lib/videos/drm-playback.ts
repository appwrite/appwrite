import {
  describeVideoDrmErrorType,
  type VideoDrmErrorAction,
} from './drm-errors'
import type { VideoDrmSystem } from './drm'

/**
 * Playing a protected video: what the browser can decrypt, which output to
 * play, and what to say when it cannot.
 *
 * Widevine, PlayReady and Clear Key play through the DASH manifests with
 * Shaka: `cmaf` (`cbcs`) or `dash` (`cenc`). Their `ContentProtection`
 * elements name every system the project can license with its license URL, so
 * that path needs no DRM configuration of its own.
 *
 * FairPlay has no DASH signalling and decrypts `cbcs` only, so it plays `cmaf`
 * alone, through CMAF's own HLS playlist, still with Shaka. That playlist names
 * no license URL: the player supplies the license and certificate URLs. The
 * `hls` output is never protected.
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
  /** Media Source Extensions, which FairPlay playback needs: Shaka fetches every request itself. */
  mse: boolean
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
    mse?: boolean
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
  const mse =
    env.mse ??
    (typeof window !== 'undefined' &&
      ('ManagedMediaSource' in window || 'MediaSource' in window))
  const support: DrmSupport = { secure, eme, allowed, mse, systems: {} }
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

/** The systems the DASH manifests name: every one but FairPlay, which has no DASH signalling. */
const DASH_SYSTEMS: VideoDrmSystem[] = ['widevine', 'playready', 'clearkey']

function schemeAnswer(support: DrmSupport, scheme: DrmScheme): boolean | null {
  const answers = DASH_SYSTEMS.map(
    (system) => support.systems[system]?.[scheme],
  )
  if (answers.some((answer) => answer === true)) return true
  if (answers.some((answer) => answer === null)) return null
  return false
}

/** FairPlay plays here: the browser has it for `cbcs`, and Shaka can fetch the stream itself. */
function fairPlayPlays(support: DrmSupport): boolean {
  const fairplay = support.systems.fairplay
  return support.mse && fairplay !== undefined && fairplay.cbcs !== false
}

/** True when FairPlay is the only system here: protected videos then play as CMAF alone. */
export function playsOnlyFairPlay(support: DrmSupport | null): boolean {
  if (!support || !fairPlayPlays(support)) return false
  return (
    schemeAnswer(support, 'cenc') === false &&
    schemeAnswer(support, 'cbcs') === false
  )
}

export type DrmBlockReason =
  'insecure' | 'unsupported' | 'fairplay-needs-cmaf' | 'embed-policy'

/**
 * How a protected video plays: through a DASH manifest, or with FairPlay
 * through CMAF's own HLS playlist. FairPlay never plays another output.
 */
export type ProtectedPlayback =
  | { kind: 'play'; output: ProtectedOutput; manifest: 'dash' }
  | { kind: 'play'; output: 'cmaf'; manifest: 'hls' }
  | { kind: 'blocked'; reason: DrmBlockReason }

/**
 * The output to play a protected video in, or why it cannot play here. A saved
 * choice is kept when the browser decrypts it; otherwise CMAF, then DASH. A
 * browser with none of the DASH systems plays CMAF with FairPlay.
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
  if (decrypts) return { kind: 'play', output: decrypts, manifest: 'dash' }
  // The browser did not say: let Shaka try.
  const unknown = available.find(
    (output) => schemeAnswer(support, SCHEME_OF[output]) === null,
  )
  if (unknown) return { kind: 'play', output: unknown, manifest: 'dash' }

  if (fairPlayPlays(support)) {
    return ready.cmaf.length > 0
      ? { kind: 'play', output: 'cmaf', manifest: 'hls' }
      : { kind: 'blocked', reason: 'fairplay-needs-cmaf' }
  }
  return { kind: 'blocked', reason: 'unsupported' }
}

/** Whether a protected output can be decrypted here, for the output menu. */
export function protectedOutputDecryptable(
  support: DrmSupport | null,
  output: ProtectedOutput,
): boolean {
  if (!support) return true
  if (schemeAnswer(support, SCHEME_OF[output]) !== false) return true
  return output === 'cmaf' && fairPlayPlays(support)
}

/** The key system Shaka asks the browser for when it plays FairPlay. */
export const FAIRPLAY_KEY_SYSTEM = 'com.apple.fps'

/**
 * Shaka's configuration for FairPlay on CMAF's HLS playlist. Only FairPlay gets
 * a license server, so the playlist's Widevine and PlayReady keys are ignored.
 * Shaka plays the stream over Media Source Extensions instead of handing the
 * playlist to Safari: then every request goes through Shaka's request filter,
 * which adds the viewer's access. Safari's own requests for the nested
 * playlists and segments could carry neither `mode=admin` nor a JWT.
 */
export function fairPlayPlayerConfig(source: {
  licenseUrl: string
  certificateUrl: string
}) {
  return {
    drm: {
      servers: { [FAIRPLAY_KEY_SYSTEM]: source.licenseUrl },
      advanced: {
        [FAIRPLAY_KEY_SYSTEM]: { serverCertificateUri: source.certificateUrl },
      },
      preferredKeySystems: [FAIRPLAY_KEY_SYSTEM],
    },
    streaming: { useNativeHlsForFairPlay: false },
  }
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
      'Use a recent Chrome, Edge, Firefox or Safari, and check that protected content is allowed in its settings.',
  },
  'fairplay-needs-cmaf': {
    title: 'This video has no format this browser can decrypt',
    message:
      'Safari and Apple devices play protected videos with FairPlay, which needs a CMAF rendition, and this video has none ready. Watch in Chrome, Edge or Firefox.',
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
  INVALID_SERVER_CERTIFICATE: 6004,
  FAILED_TO_CREATE_SESSION: 6005,
  FAILED_TO_GENERATE_LICENSE_REQUEST: 6006,
  LICENSE_REQUEST_FAILED: 6007,
  LICENSE_RESPONSE_REJECTED: 6008,
  ENCRYPTED_CONTENT_WITHOUT_DRM_INFO: 6010,
  NO_LICENSE_SERVER_GIVEN: 6012,
  EXPIRED: 6014,
  SERVER_CERTIFICATE_REQUIRED: 6015,
  SERVER_CERTIFICATE_REQUEST_FAILED: 6017,
  MISSING_EME_SUPPORT: 6020,
} as const

const MANIFEST_REQUEST = 0
const LICENSE_REQUEST = 2
const CERTIFICATE_REQUEST = 5

export const DRM_FAILURE_COPY = {
  unreachable:
    'The license server could not be reached. Check your connection and try again.',
  noSystem:
    'This browser has none of the DRM systems this project licenses. Watch in another browser, or license its DRM system in DRM providers.',
  cdm: 'The browser could not start its DRM module. Check that protected content is allowed in its settings, then try again.',
  rejected:
    'The browser could not use the license for this video. The provider may use another key or test environment.',
  certificate:
    'The browser refused the FairPlay certificate. Check the FairPlay certificate of your DRM provider.',
  fairPlayLicense:
    "The browser could not use the FairPlay license. Check that your DRM provider's FairPlay certificate belongs to the FairPlay account its license service uses.",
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
 * viewer who is not a project member. `context.fairPlay` says the failure came
 * from FairPlay, whose certificate the browser checks.
 */
export function describeDashFailure(
  error: ShakaErrorLike,
  audience: 'console' | 'end-user',
  context: { fairPlay?: boolean } = {},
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
  const toProviders: VideoDrmErrorAction =
    audience === 'console' ? 'providers' : null

  // A failed request: a license request wraps the network error in 6007, and
  // FairPlay's certificate request in 6017. Both are license routes.
  const license =
    error.code === CODE.LICENSE_REQUEST_FAILED ||
    error.code === CODE.SERVER_CERTIFICATE_REQUEST_FAILED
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
    const isLicense =
      license ||
      requestType === LICENSE_REQUEST ||
      requestType === CERTIFICATE_REQUEST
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
      return plain(DRM_FAILURE_COPY.noSystem, toProviders)
    case CODE.MISSING_EME_SUPPORT:
      return plain(DRM_FAILURE_COPY.insecure)
    case CODE.INVALID_SERVER_CERTIFICATE:
    case CODE.SERVER_CERTIFICATE_REQUIRED:
      return plain(DRM_FAILURE_COPY.certificate, toProviders)
    case CODE.FAILED_TO_GENERATE_LICENSE_REQUEST:
      // FairPlay writes its request with the certificate: a wrong one fails here.
      return context.fairPlay
        ? plain(DRM_FAILURE_COPY.certificate, toProviders)
        : plain(DRM_FAILURE_COPY.cdm)
    case CODE.FAILED_TO_CREATE_CDM:
    case CODE.FAILED_TO_ATTACH_TO_VIDEO:
    case CODE.FAILED_TO_CREATE_SESSION:
      return plain(DRM_FAILURE_COPY.cdm)
    case CODE.LICENSE_RESPONSE_REJECTED:
      return plain(
        context.fairPlay
          ? DRM_FAILURE_COPY.fairPlayLicense
          : DRM_FAILURE_COPY.rejected,
        toProviders,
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
    error.code === CODE.LICENSE_REQUEST_FAILED ||
    error.code === CODE.SERVER_CERTIFICATE_REQUEST_FAILED
      ? error.data?.[0]
      : error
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

import { VideoOutput, VideoProtection, type Models } from '@appwrite.io/console'

/**
 * Video DRM: which outputs a protected video can have, how each is encrypted,
 * and which DRM systems the project's providers license.
 *
 * A protected video is encrypted once per output with a key Appwrite makes:
 * `dash` with `cenc`, `cmaf` with `cbcs`. HLS is MPEG-TS, which these schemes
 * do not cover, so a protected video has no `hls` output.
 *
 * A provider is not a DRM system. One provider licenses the systems it is set
 * up for, and a device asks for a license by system, so everything here that
 * decides what plays is worked out in systems. The rules mirror the API's
 * (`Appwrite\Video\Provider`).
 */

export type VideoDrmSystem = 'widevine' | 'playready' | 'fairplay' | 'clearkey'

export type VideoEncryption = '' | 'cenc' | 'cbcs'

/** The provider types this Console can connect. */
export type VideoDrmProviderType = 'axinom' | 'clearkey'

/** Provider types in the order the Console lists them. Clear Key is for development only. */
export const VIDEO_DRM_PROVIDER_TYPES: VideoDrmProviderType[] = [
  'axinom',
  'clearkey',
]

export const VIDEO_DRM_PROVIDER_LABELS: Record<VideoDrmProviderType, string> = {
  axinom: 'Axinom',
  clearkey: 'Clear Key',
}

/** DRM systems in the order the Console names them. */
export const VIDEO_DRM_SYSTEMS: VideoDrmSystem[] = [
  'widevine',
  'playready',
  'fairplay',
  'clearkey',
]

export const VIDEO_DRM_SYSTEM_LABELS: Record<VideoDrmSystem, string> = {
  widevine: 'Widevine',
  playready: 'PlayReady',
  fairplay: 'FairPlay',
  clearkey: 'Clear Key',
}

/** The systems that can open each encryption scheme. */
export const VIDEO_DRM_SYSTEMS_BY_ENCRYPTION: Record<
  'cenc' | 'cbcs',
  VideoDrmSystem[]
> = {
  cenc: ['widevine', 'playready', 'clearkey'],
  cbcs: ['widevine', 'playready', 'fairplay', 'clearkey'],
}

/** The protected outputs, in the order the Console offers them. */
export const VIDEO_PROTECTED_OUTPUTS: VideoOutput[] = [
  VideoOutput.Cmaf,
  VideoOutput.Dash,
]

export function isVideoProtected(
  video: Pick<Models.Video, 'protection'> | null | undefined,
): boolean {
  return video?.protection === VideoProtection.Drm
}

/** How `output` is encrypted on a protected video; empty when it cannot be. */
export function getVideoEncryption(output: string): VideoEncryption {
  if (output === VideoOutput.Dash) return 'cenc'
  if (output === VideoOutput.Cmaf) return 'cbcs'
  return ''
}

/** The systems that can play `output` of a protected video. */
export function getVideoOutputDrmSystems(output: string): VideoDrmSystem[] {
  const encryption = getVideoEncryption(output)
  return encryption ? VIDEO_DRM_SYSTEMS_BY_ENCRYPTION[encryption] : []
}

export function isVideoDrmProviderType(
  value: unknown,
): value is VideoDrmProviderType {
  return (
    typeof value === 'string' &&
    (VIDEO_DRM_PROVIDER_TYPES as string[]).includes(value)
  )
}

export type VideoDrmProviderOptions = {
  communicationKeyId?: string
  widevineEndpoint?: string
  playreadyEndpoint?: string
  fairplayEndpoint?: string
  fairplayCertificate?: string
  duration?: number
}

/** The provider's non-secret settings. The API types `options` as free JSON. */
export function readVideoDrmProviderOptions(
  provider: Pick<Models.VideoDrmProvider, 'options'>,
): VideoDrmProviderOptions {
  const options = (provider.options ?? {}) as Record<string, unknown>
  const text = (name: string) => {
    const value = options[name]
    return typeof value === 'string' && value !== '' ? value : undefined
  }
  return {
    communicationKeyId: text('communicationKeyId'),
    widevineEndpoint: text('widevineEndpoint'),
    playreadyEndpoint: text('playreadyEndpoint'),
    fairplayEndpoint: text('fairplayEndpoint'),
    fairplayCertificate: text('fairplayCertificate'),
    duration:
      typeof options.duration === 'number' ? options.duration : undefined,
  }
}

/**
 * The DRM systems a provider licenses once it is enabled. Axinom runs one
 * license service per system, so it licenses the systems it has a service for,
 * and FairPlay only with the certificate a device needs before it can ask.
 * A type this Console does not know gives none: see `getLicensedVideoDrmSystems`.
 */
export function getVideoDrmProviderSystems(
  provider: Pick<Models.VideoDrmProvider, 'provider' | 'options'>,
): VideoDrmSystem[] {
  if (provider.provider === 'clearkey') return ['clearkey']
  if (provider.provider !== 'axinom') return []
  const options = readVideoDrmProviderOptions(provider)
  const systems: VideoDrmSystem[] = []
  if (options.widevineEndpoint) systems.push('widevine')
  if (options.playreadyEndpoint) systems.push('playready')
  if (options.fairplayEndpoint && options.fairplayCertificate)
    systems.push('fairplay')
  return systems
}

export type LicensingVideoDrmProvider = Pick<
  Models.VideoDrmProvider,
  'provider' | 'enabled' | 'options'
>

/**
 * The systems the project's enabled providers license, or null when that is
 * not known: the providers could not be read, or one that is enabled is of a
 * type this Console has no rule for (another edition of Appwrite may offer
 * more types than this one). Null leaves the decision to the API.
 */
export function getLicensedVideoDrmSystems(
  providers: LicensingVideoDrmProvider[] | null,
): VideoDrmSystem[] | null {
  if (!providers) return null
  const enabled = providers.filter((provider) => provider.enabled)
  if (enabled.some((provider) => !isVideoDrmProviderType(provider.provider)))
    return null
  const licensed = enabled.flatMap(getVideoDrmProviderSystems)
  return VIDEO_DRM_SYSTEMS.filter((system) => licensed.includes(system))
}

/**
 * The licensed systems that can play `output`, or null when the licensed
 * systems are not known.
 */
export function getLicensingVideoDrmSystems(
  output: string,
  providers: LicensingVideoDrmProvider[] | null,
): VideoDrmSystem[] | null {
  const licensed = getLicensedVideoDrmSystems(providers)
  if (!licensed) return null
  const systems = getVideoOutputDrmSystems(output)
  return licensed.filter((system) => systems.includes(system))
}

export type ProtectedOutputIssue = 'unsupported' | 'unlicensed'

/**
 * Why a protected video cannot get a rendition of `output`: `unsupported` for
 * HLS, `unlicensed` when no enabled provider licenses a system that plays its
 * scheme. Null when it can, or when the licensed systems are not known and the
 * API has to decide.
 */
export function getProtectedOutputIssue(
  output: string,
  providers: LicensingVideoDrmProvider[] | null,
): ProtectedOutputIssue | null {
  if (!getVideoEncryption(output)) return 'unsupported'
  const licensing = getLicensingVideoDrmSystems(output, providers)
  if (licensing && licensing.length === 0) return 'unlicensed'
  return null
}

import { VideoOutput, VideoProtection, type Models } from '@appwrite.io/console'

/**
 * Video DRM: which outputs a protected video can have, how each is encrypted,
 * and which of the project's DRM providers can license it.
 *
 * A protected video is encrypted once per output with a key Appwrite makes:
 * `dash` with `cenc`, `cmaf` with `cbcs`. HLS is MPEG-TS, which these schemes
 * do not cover, so a protected video has no `hls` output. The tables mirror the
 * API's (`Protection::PLAYS` in the video package).
 */

export type VideoDrmSystem = 'widevine' | 'playready' | 'fairplay' | 'clearkey'

export type VideoEncryption = '' | 'cenc' | 'cbcs'

export type VideoProviderType = VideoDrmSystem

/** Providers in the order the Console lists them. Clear Key is for development only. */
export const VIDEO_PROVIDER_TYPES: VideoProviderType[] = [
  'widevine',
  'playready',
  'fairplay',
  'clearkey',
]

export const VIDEO_PROVIDER_LABELS: Record<VideoProviderType, string> = {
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

export function isVideoProviderType(
  value: unknown,
): value is VideoProviderType {
  return (
    typeof value === 'string' &&
    (VIDEO_PROVIDER_TYPES as string[]).includes(value)
  )
}

export type VideoProviderOptions = {
  signer?: string
  endpoint?: string
  duration?: number
}

/** The provider's non-secret settings. The API types `options` as free JSON. */
export function readVideoProviderOptions(
  provider: Pick<Models.VideoProvider, 'options'>,
): VideoProviderOptions {
  const options = (provider.options ?? {}) as Record<string, unknown>
  return {
    signer: typeof options.signer === 'string' ? options.signer : undefined,
    endpoint:
      typeof options.endpoint === 'string' ? options.endpoint : undefined,
    duration:
      typeof options.duration === 'number' ? options.duration : undefined,
  }
}

/**
 * The enabled provider types that can license `output`, or null when the
 * providers are unknown (no read access, or not loaded).
 */
export function getLicensingProviderTypes(
  output: string,
  providers: Pick<Models.VideoProvider, 'provider' | 'enabled'>[] | null,
): VideoProviderType[] | null {
  if (!providers) return null
  const systems = getVideoOutputDrmSystems(output)
  return VIDEO_PROVIDER_TYPES.filter(
    (type) =>
      systems.includes(type) &&
      providers.some(
        (provider) => provider.enabled && provider.provider === type,
      ),
  )
}

export type ProtectedOutputIssue = 'unsupported' | 'unlicensed'

/**
 * Why a protected video cannot get a rendition of `output`: `unsupported` for
 * HLS, `unlicensed` when no enabled provider can license its scheme. Null when
 * it can, or when the providers are unknown and the API has to decide.
 */
export function getProtectedOutputIssue(
  output: string,
  providers: Pick<Models.VideoProvider, 'provider' | 'enabled'>[] | null,
): ProtectedOutputIssue | null {
  if (!getVideoEncryption(output)) return 'unsupported'
  const licensing = getLicensingProviderTypes(output, providers)
  if (licensing && licensing.length === 0) return 'unlicensed'
  return null
}

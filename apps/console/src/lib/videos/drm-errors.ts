import { getAppwriteErrorInfo } from '@/lib/utils/error-formatting'

/**
 * What the Console says when the API refuses a DRM step, by error type, and
 * where the person can fix it. The text is English source copy: wrap it in
 * `t()` (or `translate()`) where it renders.
 */

/** Where to send the person to fix the refusal. */
export type VideoDrmErrorAction = 'providers' | 'renditions' | 'cmaf' | null

export type VideoDrmErrorDescription = {
  type: string
  message: string
  action: VideoDrmErrorAction
}

export const VIDEO_DRM_ERROR_DESCRIPTIONS: Record<
  string,
  { message: string; action: VideoDrmErrorAction }
> = {
  video_drm_provider_not_found: {
    message:
      'This DRM provider no longer exists. It may have been deleted in another tab.',
    action: null,
  },
  video_drm_provider_already_exists: {
    message:
      'This project already has a provider of this type. Open it to update its settings.',
    action: null,
  },
  video_drm_provider_incorrect_type: {
    message:
      'This provider is of another type. Refresh the page and open it again.',
    action: null,
  },
  video_drm_provider_missing_credentials: {
    message:
      'Fill in every required field before you enable this provider, or save it turned off.',
    action: null,
  },
  video_drm_provider_conflict: {
    message:
      'Another enabled provider already licenses this DRM system. Turn it off first.',
    action: 'providers',
  },
  video_protection_output_unsupported: {
    message:
      "Protected videos can't be packaged as HLS. Create a CMAF rendition instead: HLS players read it too.",
    action: 'cmaf',
  },
  video_protection_unavailable: {
    message:
      'No enabled DRM provider can license this video. Connect and enable one in DRM providers.',
    action: 'providers',
  },
  video_protection_in_use: {
    message:
      "Protection can't change while this video has renditions. Delete its renditions first, then change the protection and create them again.",
    action: 'renditions',
  },
  video_key_not_found: {
    message:
      'This output has no encryption key yet. Licenses work once a rendition of this output is ready.',
    action: 'renditions',
  },
  video_license_not_valid: {
    message:
      "The license request isn't valid. The player has to send the request exactly as the browser's DRM module wrote it.",
    action: null,
  },
  video_license_failed: {
    message:
      'The DRM provider refused the license request. Check its communication key and license service URLs.',
    action: 'providers',
  },
}

/** Clear Key routes answer this outside development mode. */
const CLEARKEY_UNAVAILABLE = {
  message:
    'Clear Key works only when Appwrite runs in development mode. Connect Axinom in production.',
  action: null,
} as const

/** The provider routes answer this while another change to the project's providers is being saved. */
const PROVIDERS_LOCKED = {
  message:
    'Another change to the DRM providers of this project is being saved. Try again in a moment.',
  action: null,
} as const

const RATE_LIMITED = {
  message:
    'Too many license requests for this video. Wait a minute and try again.',
  action: null,
} as const

/**
 * The description of a DRM refusal, or null when `error` is not one.
 * `context.clearKey` reads `general_not_implemented` as the Clear Key refusal;
 * `context.providers` reads a locked resource as the provider routes' own;
 * `context.license` reads a rate limit as the license routes' own.
 */
export function describeVideoDrmError(
  error: unknown,
  context: { clearKey?: boolean; providers?: boolean; license?: boolean } = {},
): VideoDrmErrorDescription | null {
  const { type } = getAppwriteErrorInfo(error)
  if (!type) return null
  const known = VIDEO_DRM_ERROR_DESCRIPTIONS[type]
  if (known) return { type, ...known }
  if (context.clearKey && type === 'general_not_implemented')
    return { type, ...CLEARKEY_UNAVAILABLE }
  if (context.providers && type === 'general_resource_locked')
    return { type, ...PROVIDERS_LOCKED }
  if (context.license && type === 'general_rate_limit_exceeded')
    return { type, ...RATE_LIMITED }
  return null
}

/** The description of a DRM error type the player read from a response body. */
export function describeVideoDrmErrorType(
  type: string | null | undefined,
  context: { license?: boolean } = {},
): VideoDrmErrorDescription | null {
  if (!type) return null
  const known = VIDEO_DRM_ERROR_DESCRIPTIONS[type]
  if (known) return { type, ...known }
  if (context.license && type === 'general_rate_limit_exceeded')
    return { type, ...RATE_LIMITED }
  return null
}

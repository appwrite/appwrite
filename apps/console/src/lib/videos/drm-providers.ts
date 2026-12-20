import type { Models } from '@appwrite.io/console'
import {
  readVideoProviderOptions,
  VIDEO_PROVIDER_LABELS,
  type VideoProviderType,
} from './drm'

/**
 * The DRM provider form: its fields, their checks, and the request each
 * provider type's create or update route takes.
 *
 * Credentials (the Widevine signing key and IV, the FairPlay certificate and
 * shared secret) are write-only: the API never returns them, so an update
 * starts with them blank and sends only what was typed. Pointing a provider at
 * another server needs them again (the API refuses otherwise); clearing the
 * URL does not.
 */

/** Google's test licence service, for its published test account. */
export const WIDEVINE_TEST_ENDPOINT = 'https://license.uat.widevine.com'

/** Placeholders a PlayReady licence server URL may carry, as the API reads them. */
export const PLAYREADY_PLACEHOLDERS = [
  '{kid}',
  '{kid:base64}',
  '{key:base64}',
  '{key:hex}',
  '{type}',
] as const

/** The longest licence lifetime the API takes: a year, in seconds. */
export const VIDEO_PROVIDER_MAX_DURATION = 31536000

const MAX_NAME = 128
const MAX_CERTIFICATE = 8192
const MIN_FAIRPLAY_SECRET = 32
const MAX_FAIRPLAY_SECRET = 256

/** Write-only fields of each type, as the API stores them. */
export const VIDEO_PROVIDER_SECRETS: Record<
  VideoProviderType,
  Array<keyof VideoProviderForm>
> = {
  widevine: ['secret', 'iv'],
  playready: [],
  fairplay: ['certificate', 'secret'],
  clearkey: [],
}

export type VideoProviderForm = {
  name: string
  enabled: boolean
  /** Widevine account name. */
  signer: string
  /** Widevine signing key, or the FairPlay key server's shared secret. */
  secret: string
  /** Widevine signing IV. */
  iv: string
  /** Licence service (Widevine), licence server (PlayReady) or key server (FairPlay). */
  endpoint: string
  /** Licence lifetime in seconds, as typed. */
  duration: string
  /** FairPlay application certificate, base64 of its DER encoding. */
  certificate: string
}

export type VideoProviderFieldErrors = Partial<
  Record<keyof VideoProviderForm, string>
>

/** The form for a new provider of `type`, or for updating `provider`. */
export function getVideoProviderForm(
  type: VideoProviderType,
  provider?: Models.VideoProvider | null,
): VideoProviderForm {
  if (!provider) {
    return {
      name: VIDEO_PROVIDER_LABELS[type],
      enabled: true,
      signer: '',
      secret: '',
      iv: '',
      endpoint: '',
      duration: '',
      certificate: '',
    }
  }
  const options = readVideoProviderOptions(provider)
  return {
    name: provider.name,
    enabled: provider.enabled,
    signer: options.signer ?? '',
    secret: '',
    iv: '',
    endpoint: options.endpoint ?? '',
    duration:
      options.duration !== undefined && options.duration > 0
        ? String(options.duration)
        : '',
    certificate: '',
  }
}

const HEX = '0123456789abcdefABCDEF'
const DIGITS = '0123456789'
const BASE64 =
  'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'

const consistsOf = (value: string, alphabet: string) =>
  [...value].every((char) => alphabet.includes(char))

const isHex = (value: string, length: number) =>
  value.length === length && consistsOf(value, HEX)

const isWholeNumber = (value: string) =>
  value.length > 0 && consistsOf(value, DIGITS)

const isUrl = (value: string) => {
  try {
    const url = new URL(value)
    return url.protocol === 'https:' || url.protocol === 'http:'
  } catch {
    return false
  }
}

const isBase64 = (value: string) => {
  if (value.length === 0 || value.length % 4 !== 0) return false
  const body = value.endsWith('==')
    ? value.slice(0, -2)
    : value.endsWith('=')
      ? value.slice(0, -1)
      : value
  return consistsOf(body, BASE64)
}

/** Whether an update points the provider at another server, which needs its secrets again. */
export function isVideoProviderEndpointChanged(
  form: VideoProviderForm,
  provider?: Models.VideoProvider | null,
): boolean {
  if (!provider) return false
  const endpoint = form.endpoint.trim()
  return (
    endpoint !== '' &&
    endpoint !== (readVideoProviderOptions(provider).endpoint ?? '')
  )
}

/** The English message for each field that would be refused, keyed by field. */
export function getVideoProviderFieldErrors(
  type: VideoProviderType,
  form: VideoProviderForm,
  provider?: Models.VideoProvider | null,
): VideoProviderFieldErrors {
  const errors: VideoProviderFieldErrors = {}
  const creating = !provider
  // A blank secret keeps the stored one, unless the provider moves to another server.
  const secretRequired =
    creating || isVideoProviderEndpointChanged(form, provider)

  const name = form.name.trim()
  if (!name) errors.name = 'Enter a name.'
  else if (name.length > MAX_NAME) errors.name = 'Use at most 128 characters.'

  const endpoint = form.endpoint.trim()
  const duration = form.duration.trim()
  if (
    duration &&
    (!isWholeNumber(duration) || Number(duration) > VIDEO_PROVIDER_MAX_DURATION)
  ) {
    errors.duration = 'Enter a whole number of seconds, at most 31536000.'
  }

  switch (type) {
    case 'widevine': {
      if (!form.signer.trim()) errors.signer = 'Enter the account name.'
      if (form.secret || secretRequired) {
        if (!isHex(form.secret.trim(), 64))
          errors.secret = 'Enter the 64 hex characters of the signing key.'
      }
      if (form.iv || secretRequired) {
        if (!isHex(form.iv.trim(), 32))
          errors.iv = 'Enter the 32 hex characters of the signing IV.'
      }
      if (endpoint && !isUrl(endpoint))
        errors.endpoint = 'Enter a URL that starts with https://.'
      break
    }
    case 'playready': {
      if (!endpoint) errors.endpoint = 'Enter the license server URL.'
      else if (!isUrl(fillPlaceholders(endpoint)))
        errors.endpoint = 'Enter a URL that starts with https://.'
      else if (hasUnknownPlaceholder(endpoint))
        errors.endpoint =
          'Use only the placeholders {kid}, {kid:base64}, {key:base64}, {key:hex} and {type}.'
      else if (
        !endpoint.includes('{key:base64}') &&
        !endpoint.includes('{key:hex}')
      )
        errors.endpoint =
          'Add {key:base64} or {key:hex}: the license server needs the content key.'
      break
    }
    case 'fairplay': {
      const certificate = form.certificate.trim()
      if (certificate || secretRequired) {
        if (!certificate)
          errors.certificate = 'Add the application certificate.'
        else if (certificate.length > MAX_CERTIFICATE)
          errors.certificate =
            'The certificate is too large: at most 8192 characters of base64.'
        else if (!isBase64(certificate))
          errors.certificate =
            'Paste the certificate as base64, or upload the .cer file.'
      }
      if (!endpoint) errors.endpoint = 'Enter the URL of your key server.'
      else if (!isUrl(endpoint))
        errors.endpoint = 'Enter a URL that starts with https://.'
      if (form.secret || secretRequired) {
        const secret = form.secret.trim()
        if (
          secret.length < MIN_FAIRPLAY_SECRET ||
          secret.length > MAX_FAIRPLAY_SECRET
        )
          errors.secret = 'Use between 32 and 256 characters.'
      }
      break
    }
    case 'clearkey':
      break
  }

  return errors
}

const fillPlaceholders = (endpoint: string) =>
  PLAYREADY_PLACEHOLDERS.reduce(
    (url, placeholder) => url.split(placeholder).join('x'),
    endpoint,
  )

const hasUnknownPlaceholder = (endpoint: string) => {
  const rest = PLAYREADY_PLACEHOLDERS.reduce(
    (url, placeholder) => url.split(placeholder).join(''),
    endpoint,
  )
  return rest.includes('{') || rest.includes('}')
}

/** Create parameters of each type, without the provider ID. */
export type VideoProviderParams = {
  name: string
  enabled: boolean
  signer?: string
  secret?: string
  iv?: string
  endpoint?: string
  duration?: number
  certificate?: string
}

/**
 * The request for creating a provider, or the changes for updating `provider`:
 * an update sends what changed and the secrets that were typed.
 */
export function toVideoProviderParams(
  type: VideoProviderType,
  form: VideoProviderForm,
  provider?: Models.VideoProvider | null,
): VideoProviderParams {
  const name = form.name.trim()
  const endpoint = form.endpoint.trim()
  const duration = form.duration.trim()
  const params: VideoProviderParams = { name, enabled: form.enabled }

  if (!provider) {
    switch (type) {
      case 'widevine':
        params.signer = form.signer.trim()
        params.secret = form.secret.trim()
        params.iv = form.iv.trim()
        if (endpoint) params.endpoint = endpoint
        if (duration) params.duration = Number(duration)
        break
      case 'playready':
        params.endpoint = endpoint
        break
      case 'fairplay':
        params.certificate = form.certificate.trim()
        params.endpoint = endpoint
        params.secret = form.secret.trim()
        if (duration) params.duration = Number(duration)
        break
      case 'clearkey':
        break
    }
    return params
  }

  const initial = getVideoProviderForm(type, provider)
  if (type === 'widevine' && form.signer.trim() !== initial.signer)
    params.signer = form.signer.trim()
  if (type !== 'clearkey' && endpoint !== initial.endpoint)
    params.endpoint = endpoint
  if (
    (type === 'widevine' || type === 'fairplay') &&
    duration !== initial.duration
  )
    params.duration = duration ? Number(duration) : 0
  for (const field of VIDEO_PROVIDER_SECRETS[type]) {
    const value = form[field]
    if (typeof value === 'string' && value.trim()) {
      ;(params as Record<string, unknown>)[field] = value.trim()
    }
  }
  return params
}

/** Whether the form differs from the provider it updates. */
export function hasVideoProviderChanges(
  type: VideoProviderType,
  form: VideoProviderForm,
  provider: Models.VideoProvider,
): boolean {
  const params = toVideoProviderParams(type, form, provider)
  return (
    params.name !== provider.name ||
    params.enabled !== provider.enabled ||
    Object.keys(params).some((key) => key !== 'name' && key !== 'enabled')
  )
}

/**
 * The base64 of a FairPlay certificate: the DER bytes of an uploaded `.cer`,
 * or a pasted PEM without its armour.
 */
export async function readCertificateFile(file: Blob): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  const text = new TextDecoder().decode(bytes)
  if (text.includes('-----BEGIN')) return stripPemArmour(text)
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

/** The base64 body of a PEM certificate, or the text unchanged when it is not PEM. */
export function stripPemArmour(text: string): string {
  if (!text.includes('-----BEGIN')) return text.trim()
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith('-----'))
    .join('')
}

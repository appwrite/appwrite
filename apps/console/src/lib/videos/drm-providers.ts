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
        else if (
          !isX509Certificate(decodeBase64(certificate) ?? new Uint8Array())
        )
          errors.certificate = NOT_A_CERTIFICATE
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
 * Said of anything given as the FairPlay certificate that is not one. Appwrite
 * serves the certificate to every device that plays a protected video, so a
 * private key or provisioning data put there by mistake would be published.
 */
export const NOT_A_CERTIFICATE =
  'This is not a certificate. Use the FairPlay certificate (.cer), never the private key: every device that plays a protected video fetches it.'

/**
 * The base64 of the FairPlay certificate in an uploaded file: the DER bytes of
 * a `.cer`, or the `CERTIFICATE` block of a PEM file, whatever else the file
 * holds. Throws `NOT_A_CERTIFICATE` for anything else, so a private key never
 * reaches the form.
 */
export async function readCertificateFile(file: Blob): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  const text = new TextDecoder().decode(bytes)
  const base64 = text.includes('-----BEGIN')
    ? pemCertificate(text)
    : encodeBase64(bytes)
  const der = base64 === null ? null : decodeBase64(base64)
  if (base64 === null || der === null || !isX509Certificate(der)) {
    throw new Error(NOT_A_CERTIFICATE)
  }
  return base64
}

/** The base64 body of the first `CERTIFICATE` block of a PEM text, or null without one. */
export function pemCertificate(text: string): string | null {
  const begin = '-----BEGIN CERTIFICATE-----'
  const start = text.indexOf(begin)
  if (start === -1) return null
  const end = text.indexOf('-----END CERTIFICATE-----', start)
  if (end === -1) return null
  return text
    .slice(start + begin.length, end)
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .join('')
}

function encodeBase64(bytes: Uint8Array): string {
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary)
}

function decodeBase64(value: string): Uint8Array | null {
  if (!isBase64(value)) return null
  return Uint8Array.from(atob(value), (char) => char.charCodeAt(0))
}

const DER_SEQUENCE = 0x30
const DER_INTEGER = 0x02
const DER_BIT_STRING = 0x03
/** `[0]`, constructed: the version of a v2 or v3 certificate. */
const DER_VERSION = 0xa0

/** One DER element at `offset`: its tag, and where its content starts and ends. */
function readDer(
  bytes: Uint8Array,
  offset: number,
): { tag: number; start: number; end: number } | null {
  if (offset + 2 > bytes.length) return null
  const tag = bytes[offset]
  let length = bytes[offset + 1]
  let start = offset + 2
  if (length & 0x80) {
    const count = length & 0x7f
    if (count === 0 || count > 4 || start + count > bytes.length) return null
    length = 0
    for (let index = 0; index < count; index++) {
      length = length * 256 + bytes[start + index]
    }
    start += count
  }
  const end = start + length
  return end <= bytes.length ? { tag, start, end } : null
}

/**
 * Whether `der` has the shape of an X.509 certificate: one SEQUENCE of the
 * signed part (a SEQUENCE opening with the version or the serial number), the
 * signature algorithm (a SEQUENCE) and the signature (a BIT STRING). Private
 * keys, public keys and provisioning data never have that shape. The API reads
 * the certificate in full.
 */
export function isX509Certificate(der: Uint8Array): boolean {
  const certificate = readDer(der, 0)
  if (
    !certificate ||
    certificate.tag !== DER_SEQUENCE ||
    certificate.end !== der.length
  )
    return false
  const signed = readDer(der, certificate.start)
  if (!signed || signed.tag !== DER_SEQUENCE) return false
  const first = readDer(der, signed.start)
  if (!first || (first.tag !== DER_VERSION && first.tag !== DER_INTEGER))
    return false
  const algorithm = readDer(der, signed.end)
  if (!algorithm || algorithm.tag !== DER_SEQUENCE) return false
  const signature = readDer(der, algorithm.end)
  return (
    signature !== null &&
    signature.tag === DER_BIT_STRING &&
    signature.end === certificate.end
  )
}

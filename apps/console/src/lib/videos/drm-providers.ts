import type { Models } from '@appwrite.io/console'
import {
  readVideoDrmProviderOptions,
  VIDEO_DRM_PROVIDER_LABELS,
  type VideoDrmProviderType,
} from './drm'

/**
 * The DRM provider form: its fields, their checks, and the request each
 * provider type's create or update route takes.
 *
 * An Axinom provider holds the tenant's communication key and one license
 * service per DRM system. The key is write-only: the API never returns it, so
 * an update starts with it blank and sends it only when it was typed. Pointing
 * a license service at another address needs the key again (the API refuses
 * otherwise, since a key only signs for the service it was given for);
 * clearing an address does not. Everything else is returned and shown.
 *
 * The checks mirror the API's (`Appwrite\Video\Provider`, `missing()` and
 * `invalid()`), so what the form lets through the API accepts.
 */

/** The license services of an Axinom tenant, one per DRM system, as the API names them. */
export const AXINOM_ENDPOINTS = [
  'widevineEndpoint',
  'playreadyEndpoint',
  'fairplayEndpoint',
] as const

export type AxinomEndpoint = (typeof AXINOM_ENDPOINTS)[number]

/** The longest license lifetime the API takes: a year, in seconds. */
export const VIDEO_DRM_PROVIDER_MAX_DURATION = 31536000

const MAX_NAME = 128
const MAX_ENDPOINT = 2048
const MAX_CERTIFICATE = 8192
/** A communication key is 32 bytes. */
const COMMUNICATION_KEY_BYTES = 32

export type VideoDrmProviderForm = {
  name: string
  enabled: boolean
  /** ID of the tenant's communication key, a GUID. */
  communicationKeyId: string
  /** The communication key, 32 bytes in base64. Write-only. */
  communicationKey: string
  widevineEndpoint: string
  playreadyEndpoint: string
  fairplayEndpoint: string
  /** FairPlay application certificate, base64 of its DER encoding. */
  fairplayCertificate: string
  /** License lifetime in seconds, as typed. */
  duration: string
}

/** `endpoints` is said of the three license services together. */
export type VideoDrmProviderFieldErrors = Partial<
  Record<keyof VideoDrmProviderForm | 'endpoints', string>
>

/** The form for a new provider of `type`, or for updating `provider`. */
export function getVideoDrmProviderForm(
  type: VideoDrmProviderType,
  provider?: Models.VideoDrmProvider | null,
): VideoDrmProviderForm {
  if (!provider) {
    return {
      name: VIDEO_DRM_PROVIDER_LABELS[type],
      enabled: true,
      communicationKeyId: '',
      communicationKey: '',
      widevineEndpoint: '',
      playreadyEndpoint: '',
      fairplayEndpoint: '',
      fairplayCertificate: '',
      duration: '',
    }
  }
  const options = readVideoDrmProviderOptions(provider)
  return {
    name: provider.name,
    enabled: provider.enabled,
    communicationKeyId: options.communicationKeyId ?? '',
    communicationKey: '',
    widevineEndpoint: options.widevineEndpoint ?? '',
    playreadyEndpoint: options.playreadyEndpoint ?? '',
    fairplayEndpoint: options.fairplayEndpoint ?? '',
    fairplayCertificate: options.fairplayCertificate ?? '',
    duration:
      options.duration !== undefined && options.duration > 0
        ? String(options.duration)
        : '',
  }
}

const HEX = '0123456789abcdefABCDEF'
const DIGITS = '0123456789'
const BASE64 =
  'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
const WHITESPACE = ' \t\n\r\f\v'

const consistsOf = (value: string, alphabet: string) =>
  [...value].every((char) => alphabet.includes(char))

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

/** Whether `value` is a GUID: hexadecimal digits in groups of 8, 4, 4, 4 and 12. */
const isGuid = (value: string) => {
  const groups = value.split('-')
  return (
    groups.length === 5 &&
    [8, 4, 4, 4, 12].every(
      (length, index) => groups[index].length === length,
    ) &&
    consistsOf(groups.join(''), HEX)
  )
}

/** Whether `value` is a communication key: 32 bytes, written as canonical base64. */
const isCommunicationKey = (value: string) => {
  const bytes = decodeBase64(value)
  return (
    bytes !== null &&
    bytes.length === COMMUNICATION_KEY_BYTES &&
    encodeBase64(bytes) === value
  )
}

/**
 * A certificate as the API takes it, from what was pasted: the base64 of its
 * DER encoding, without PEM armor, line breaks or spaces.
 */
export function normalizeCertificate(text: string): string {
  const base64 = text.includes('-----BEGIN') ? pemCertificate(text) : text
  return [...(base64 ?? '')]
    .filter((char) => !WHITESPACE.includes(char))
    .join('')
}

/**
 * Whether an update points a license service at another address, which needs
 * the communication key again. Clearing an address does not.
 */
export function isVideoDrmProviderEndpointChanged(
  form: VideoDrmProviderForm,
  provider?: Models.VideoDrmProvider | null,
): boolean {
  if (!provider) return false
  const options = readVideoDrmProviderOptions(provider)
  return AXINOM_ENDPOINTS.some((endpoint) => {
    const value = form[endpoint].trim()
    return value !== '' && value !== (options[endpoint] ?? '')
  })
}

/** The English message for each field that would be refused, keyed by field. */
export function getVideoDrmProviderFieldErrors(
  type: VideoDrmProviderType,
  form: VideoDrmProviderForm,
  provider?: Models.VideoDrmProvider | null,
): VideoDrmProviderFieldErrors {
  const errors: VideoDrmProviderFieldErrors = {}

  const name = form.name.trim()
  if (!name) errors.name = 'Enter a name.'
  else if (name.length > MAX_NAME) errors.name = 'Use at most 128 characters.'

  if (type !== 'axinom') return errors

  const creating = !provider

  // The API takes both on create, whatever the switch says. A provider that is
  // turned off may be saved without the ID later; an enabled one never.
  const communicationKeyId = form.communicationKeyId.trim()
  if (!communicationKeyId) {
    if (creating || form.enabled)
      errors.communicationKeyId = 'Enter the communication key ID.'
  } else if (!isGuid(communicationKeyId)) {
    errors.communicationKeyId =
      'Enter the ID as a GUID, like 01234567-89ab-cdef-0123-456789abcdef.'
  }

  // A blank key keeps the stored one, unless a license service moves.
  const communicationKey = form.communicationKey.trim()
  if (
    !creating &&
    !communicationKey &&
    isVideoDrmProviderEndpointChanged(form, provider)
  ) {
    errors.communicationKey =
      'Enter it again: a license service URL changed, and the key only signs for the service it was given for.'
  } else if (
    (communicationKey || creating) &&
    !isCommunicationKey(communicationKey)
  ) {
    errors.communicationKey =
      'Enter the communication key: 32 bytes in base64, 44 characters.'
  }

  for (const endpoint of AXINOM_ENDPOINTS) {
    const value = form[endpoint].trim()
    if (value && (!isUrl(value) || value.length > MAX_ENDPOINT))
      errors[endpoint] = 'Enter a URL that starts with https://.'
  }
  if (
    form.enabled &&
    AXINOM_ENDPOINTS.every((endpoint) => !form[endpoint].trim())
  ) {
    errors.endpoints =
      'Enter the license service of at least one DRM system, or save the provider turned off.'
  }

  const certificate = normalizeCertificate(form.fairplayCertificate)
  if (certificate) {
    if (certificate.length > MAX_CERTIFICATE)
      errors.fairplayCertificate =
        'The certificate is too large: at most 8192 characters of base64.'
    else if (!isBase64(certificate))
      errors.fairplayCertificate =
        'Paste the certificate as base64, or upload the .cer file.'
    else if (!isX509Certificate(decodeBase64(certificate) ?? new Uint8Array()))
      errors.fairplayCertificate = NOT_A_CERTIFICATE
  } else if (form.fairplayCertificate.trim()) {
    // Something was pasted and none of it is a certificate, such as a PEM
    // block of another kind.
    errors.fairplayCertificate = NOT_A_CERTIFICATE
  } else if (form.enabled && form.fairplayEndpoint.trim()) {
    errors.fairplayCertificate =
      'Add the FairPlay certificate: Apple devices fetch it before they ask for a license.'
  }

  const duration = form.duration.trim()
  if (
    duration &&
    (!isWholeNumber(duration) ||
      Number(duration) > VIDEO_DRM_PROVIDER_MAX_DURATION)
  ) {
    errors.duration = 'Enter a whole number of seconds, at most 31536000.'
  }

  return errors
}

/** Create parameters of each type, without the provider ID. */
export type VideoDrmProviderParams = {
  name: string
  enabled: boolean
  communicationKeyId?: string
  communicationKey?: string
  widevineEndpoint?: string
  playreadyEndpoint?: string
  fairplayEndpoint?: string
  fairplayCertificate?: string
  duration?: number
}

/**
 * The request for creating a provider, or the changes for updating `provider`:
 * an update sends what changed, and the key only when it was typed. An empty
 * value clears what is stored, and 0 clears the duration.
 */
export function toVideoDrmProviderParams(
  type: VideoDrmProviderType,
  form: VideoDrmProviderForm,
  provider?: Models.VideoDrmProvider | null,
): VideoDrmProviderParams {
  const params: VideoDrmProviderParams = {
    name: form.name.trim(),
    enabled: form.enabled,
  }
  if (type !== 'axinom') return params

  const communicationKeyId = form.communicationKeyId.trim()
  const communicationKey = form.communicationKey.trim()
  const certificate = normalizeCertificate(form.fairplayCertificate)
  const duration = form.duration.trim()

  if (!provider) {
    params.communicationKeyId = communicationKeyId
    params.communicationKey = communicationKey
    for (const endpoint of AXINOM_ENDPOINTS) {
      const value = form[endpoint].trim()
      if (value) params[endpoint] = value
    }
    if (certificate) params.fairplayCertificate = certificate
    if (duration) params.duration = Number(duration)
    return params
  }

  const initial = getVideoDrmProviderForm(type, provider)
  if (communicationKeyId !== initial.communicationKeyId)
    params.communicationKeyId = communicationKeyId
  if (communicationKey) params.communicationKey = communicationKey
  for (const endpoint of AXINOM_ENDPOINTS) {
    const value = form[endpoint].trim()
    if (value !== initial[endpoint]) params[endpoint] = value
  }
  if (certificate !== initial.fairplayCertificate)
    params.fairplayCertificate = certificate
  if (duration !== initial.duration)
    params.duration = duration ? Number(duration) : 0
  return params
}

/** Whether the form differs from the provider it updates. */
export function hasVideoDrmProviderChanges(
  type: VideoDrmProviderType,
  form: VideoDrmProviderForm,
  provider: Models.VideoDrmProvider,
): boolean {
  const params = toVideoDrmProviderParams(type, form, provider)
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

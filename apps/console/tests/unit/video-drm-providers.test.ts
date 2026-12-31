import { describe, expect, test } from 'bun:test'
import { generateKeyPairSync } from 'node:crypto'
import { readFileSync } from 'node:fs'
import type { Models } from '@appwrite.io/console'
import {
  getVideoDrmProviderFieldErrors,
  getVideoDrmProviderForm,
  hasVideoDrmProviderChanges,
  isVideoDrmProviderEndpointChanged,
  isX509Certificate,
  normalizeCertificate,
  NOT_A_CERTIFICATE,
  pemCertificate,
  readCertificateFile,
  toVideoDrmProviderParams,
  type VideoDrmProviderForm,
} from '@/lib/videos/drm-providers'

/** A FairPlay application certificate, DER: self-signed for tests, its private key never kept. */
const CERTIFICATE = new Uint8Array(
  readFileSync(new URL('./fixtures/fairplay.cer', import.meta.url)),
)
const CERTIFICATE_BASE64 = Buffer.from(CERTIFICATE).toString('base64')
const pem = (label: string, der: Uint8Array) =>
  `-----BEGIN ${label}-----\n${(
    Buffer.from(der)
      .toString('base64')
      .match(/.{1,64}/g) ?? []
  ).join('\n')}\n-----END ${label}-----\n`

/** Key files a person could pick by mistake: never certificates. */
const rsa = generateKeyPairSync('rsa', { modulusLength: 2048 })
const ec = generateKeyPairSync('ec', { namedCurve: 'prime256v1' })
const PKCS8_KEY = new Uint8Array(
  rsa.privateKey.export({ type: 'pkcs8', format: 'der' }),
)
const PKCS1_KEY = new Uint8Array(
  rsa.privateKey.export({ type: 'pkcs1', format: 'der' }),
)
const SEC1_KEY = new Uint8Array(
  ec.privateKey.export({ type: 'sec1', format: 'der' }),
)
const PUBLIC_KEY = new Uint8Array(
  rsa.publicKey.export({ type: 'spki', format: 'der' }),
)

const KEY_ID = '01234567-89ab-cdef-0123-456789abcdef'
/** A communication key as Axinom issues one: 32 bytes in base64. Made here, so it is nobody's. */
const KEY = Buffer.alloc(32, 7).toString('base64')
const OTHER_KEY = Buffer.alloc(32, 9).toString('base64')
const WIDEVINE =
  'https://tenant.drm-widevine-licensing.axprod.net/AcquireLicense'
const PLAYREADY =
  'https://tenant.drm-playready-licensing.axprod.net/AcquireLicense'
const FAIRPLAY =
  'https://tenant.drm-fairplay-licensing.axprod.net/AcquireLicense'

function provider(
  options: Record<string, unknown> = {},
  patch: Partial<Models.VideoDrmProvider> = {},
): Models.VideoDrmProvider {
  return {
    $id: 'axinom-provider',
    $createdAt: '',
    $updatedAt: '',
    name: 'Axinom',
    provider: 'axinom',
    enabled: true,
    options,
    ...patch,
  }
}

/** A new Axinom provider with its communication key and a Widevine service. */
function form(patch: Partial<VideoDrmProviderForm> = {}): VideoDrmProviderForm {
  return {
    ...getVideoDrmProviderForm('axinom'),
    communicationKeyId: KEY_ID,
    communicationKey: KEY,
    widevineEndpoint: WIDEVINE,
    ...patch,
  }
}

describe('Axinom provider form', () => {
  test('connects with the communication key and the license services given', () => {
    const filled = form({
      fairplayEndpoint: FAIRPLAY,
      fairplayCertificate: CERTIFICATE_BASE64,
    })
    expect(getVideoDrmProviderFieldErrors('axinom', filled)).toEqual({})
    expect(toVideoDrmProviderParams('axinom', filled)).toEqual({
      name: 'Axinom',
      enabled: true,
      communicationKeyId: KEY_ID,
      communicationKey: KEY,
      widevineEndpoint: WIDEVINE,
      fairplayEndpoint: FAIRPLAY,
      fairplayCertificate: CERTIFICATE_BASE64,
    })
  })

  test('refuses a key ID that is not a GUID', () => {
    for (const communicationKeyId of [
      '0123456789abcdef0123456789abcdef',
      '01234567-89ab-cdef-0123-456789abcdeg',
      '01234567-89ab-cdef-0123-456789abcde',
      '',
    ]) {
      expect(
        Object.keys(
          getVideoDrmProviderFieldErrors(
            'axinom',
            form({ communicationKeyId }),
          ),
        ),
      ).toEqual(['communicationKeyId'])
    }
  })

  test('refuses a key that is not 32 bytes of base64', () => {
    for (const communicationKey of [
      Buffer.alloc(31, 7).toString('base64'),
      Buffer.alloc(33, 7).toString('base64'),
      Buffer.alloc(32, 7).toString('hex'),
      KEY.slice(0, -1),
      '',
    ]) {
      expect(
        Object.keys(
          getVideoDrmProviderFieldErrors('axinom', form({ communicationKey })),
        ),
      ).toEqual(['communicationKey'])
    }
  })

  test('needs one license service to be enabled, and none to be saved turned off', () => {
    const none = form({ widevineEndpoint: '' })
    expect(Object.keys(getVideoDrmProviderFieldErrors('axinom', none))).toEqual(
      ['endpoints'],
    )
    expect(
      getVideoDrmProviderFieldErrors('axinom', { ...none, enabled: false }),
    ).toEqual({})
  })

  test('needs the FairPlay certificate with the FairPlay service to be enabled', () => {
    const withoutCertificate = form({ fairplayEndpoint: FAIRPLAY })
    expect(
      Object.keys(getVideoDrmProviderFieldErrors('axinom', withoutCertificate)),
    ).toEqual(['fairplayCertificate'])
    expect(
      getVideoDrmProviderFieldErrors('axinom', {
        ...withoutCertificate,
        enabled: false,
      }),
    ).toEqual({})
    // The certificate alone licenses nothing, and is refused by nobody.
    expect(
      getVideoDrmProviderFieldErrors(
        'axinom',
        form({ fairplayCertificate: CERTIFICATE_BASE64 }),
      ),
    ).toEqual({})
  })

  test('refuses a license service that is not a URL', () => {
    expect(
      Object.keys(
        getVideoDrmProviderFieldErrors(
          'axinom',
          form({ playreadyEndpoint: 'tenant.drm-playready-licensing' }),
        ),
      ),
    ).toEqual(['playreadyEndpoint'])
  })

  test('keeps the stored key when an update leaves it blank', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
    })
    const update = {
      ...getVideoDrmProviderForm('axinom', stored),
      name: 'Renamed',
    }
    expect(update.communicationKey).toBe('')
    expect(getVideoDrmProviderFieldErrors('axinom', update, stored)).toEqual({})
    expect(toVideoDrmProviderParams('axinom', update, stored)).toEqual({
      name: 'Renamed',
      enabled: true,
    })
  })

  test('asks for the key again when a license service moves', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
    })
    const moved = {
      ...getVideoDrmProviderForm('axinom', stored),
      widevineEndpoint: WIDEVINE.replace('tenant', 'other'),
    }
    expect(isVideoDrmProviderEndpointChanged(moved, stored)).toBe(true)
    // The message says why a key that is already stored is asked for.
    expect(getVideoDrmProviderFieldErrors('axinom', moved, stored)).toEqual({
      communicationKey:
        'Enter it again: a license service URL changed, and the key only signs for the service it was given for.',
    })
    // A key that is typed wrong is told what a key looks like.
    expect(
      getVideoDrmProviderFieldErrors(
        'axinom',
        { ...moved, communicationKey: 'not a key' },
        stored,
      ),
    ).toEqual({
      communicationKey:
        'Enter the communication key: 32 bytes in base64, 44 characters.',
    })

    const typed = { ...moved, communicationKey: OTHER_KEY }
    expect(getVideoDrmProviderFieldErrors('axinom', typed, stored)).toEqual({})
    expect(toVideoDrmProviderParams('axinom', typed, stored)).toEqual({
      name: 'Axinom',
      enabled: true,
      communicationKey: OTHER_KEY,
      widevineEndpoint: WIDEVINE.replace('tenant', 'other'),
    })
  })

  test('asks for the key again when a license service is added', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
    })
    const added = {
      ...getVideoDrmProviderForm('axinom', stored),
      playreadyEndpoint: PLAYREADY,
    }
    expect(isVideoDrmProviderEndpointChanged(added, stored)).toBe(true)
    expect(
      Object.keys(getVideoDrmProviderFieldErrors('axinom', added, stored)),
    ).toEqual(['communicationKey'])
  })

  test('needs no key to clear a license service', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
      playreadyEndpoint: PLAYREADY,
    })
    const cleared = {
      ...getVideoDrmProviderForm('axinom', stored),
      widevineEndpoint: '',
    }
    expect(isVideoDrmProviderEndpointChanged(cleared, stored)).toBe(false)
    expect(getVideoDrmProviderFieldErrors('axinom', cleared, stored)).toEqual(
      {},
    )
    expect(toVideoDrmProviderParams('axinom', cleared, stored)).toEqual({
      name: 'Axinom',
      enabled: true,
      widevineEndpoint: '',
    })
  })

  test('shows the stored certificate, and sends it only when it changes', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      fairplayEndpoint: FAIRPLAY,
      fairplayCertificate: CERTIFICATE_BASE64,
    })
    const untouched = getVideoDrmProviderForm('axinom', stored)
    expect(untouched.fairplayCertificate).toBe(CERTIFICATE_BASE64)
    expect(toVideoDrmProviderParams('axinom', untouched, stored)).toEqual({
      name: 'Axinom',
      enabled: true,
    })
    expect(
      toVideoDrmProviderParams(
        'axinom',
        { ...untouched, enabled: false, fairplayCertificate: '' },
        stored,
      ),
    ).toEqual({ name: 'Axinom', enabled: false, fairplayCertificate: '' })
  })

  test('sends the certificate as base64, whatever form it was pasted in', () => {
    const wrapped = (CERTIFICATE_BASE64.match(/.{1,64}/g) ?? []).join('\r\n')
    for (const fairplayCertificate of [
      pem('CERTIFICATE', CERTIFICATE),
      wrapped,
      `  ${CERTIFICATE_BASE64}\n`,
    ]) {
      const pasted = form({ fairplayEndpoint: FAIRPLAY, fairplayCertificate })
      expect(getVideoDrmProviderFieldErrors('axinom', pasted)).toEqual({})
      expect(
        toVideoDrmProviderParams('axinom', pasted).fairplayCertificate,
      ).toBe(CERTIFICATE_BASE64)
    }
    expect(normalizeCertificate(pem('CERTIFICATE', CERTIFICATE))).toBe(
      CERTIFICATE_BASE64,
    )
  })

  test('refuses a private key pasted as the certificate, which every device would fetch', () => {
    for (const fairplayCertificate of [
      Buffer.from(PKCS8_KEY).toString('base64'),
      Buffer.from(PKCS1_KEY).toString('base64'),
      Buffer.from(SEC1_KEY).toString('base64'),
      pem('PRIVATE KEY', PKCS8_KEY),
      btoa('certificate'),
    ]) {
      expect(
        getVideoDrmProviderFieldErrors(
          'axinom',
          form({ fairplayEndpoint: FAIRPLAY, fairplayCertificate }),
        ).fairplayCertificate,
      ).toBe(NOT_A_CERTIFICATE)
    }
    expect(
      getVideoDrmProviderFieldErrors(
        'axinom',
        form({ fairplayCertificate: 'not base64!' }),
      ).fairplayCertificate,
    ).toContain('base64')
  })

  test('takes a duration in whole seconds up to a year', () => {
    expect(
      getVideoDrmProviderFieldErrors('axinom', form({ duration: '3600' })),
    ).toEqual({})
    expect(
      toVideoDrmProviderParams('axinom', form({ duration: '3600' })),
    ).toMatchObject({ duration: 3600 })
    for (const duration of ['1.5', '31536001', '-1']) {
      expect(
        Object.keys(
          getVideoDrmProviderFieldErrors('axinom', form({ duration })),
        ),
      ).toEqual(['duration'])
    }
  })

  test('clears the duration with 0, which the API reads as none', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
      duration: 60,
    })
    const cleared = {
      ...getVideoDrmProviderForm('axinom', stored),
      duration: '',
    }
    expect(toVideoDrmProviderParams('axinom', cleared, stored)).toEqual({
      name: 'Axinom',
      enabled: true,
      duration: 0,
    })
  })

  test('sees no change in an untouched update, and one in any field', () => {
    const stored = provider({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
      playreadyEndpoint: PLAYREADY,
      fairplayEndpoint: FAIRPLAY,
      fairplayCertificate: CERTIFICATE_BASE64,
      duration: 60,
    })
    const untouched = getVideoDrmProviderForm('axinom', stored)
    expect(hasVideoDrmProviderChanges('axinom', untouched, stored)).toBe(false)
    for (const patch of [
      { name: 'Renamed' },
      { enabled: false },
      { communicationKey: OTHER_KEY },
      { playreadyEndpoint: '' },
      { duration: '61' },
    ] as Partial<VideoDrmProviderForm>[]) {
      expect(
        hasVideoDrmProviderChanges(
          'axinom',
          { ...untouched, ...patch },
          stored,
        ),
      ).toBe(true)
    }
  })
})

describe('Clear Key provider form', () => {
  test('has a name and a switch, and nothing else to send', () => {
    const clearKey = getVideoDrmProviderForm('clearkey')
    expect(getVideoDrmProviderFieldErrors('clearkey', clearKey)).toEqual({})
    expect(
      toVideoDrmProviderParams('clearkey', {
        ...clearKey,
        communicationKeyId: KEY_ID,
        widevineEndpoint: WIDEVINE,
      }),
    ).toEqual({ name: 'Clear Key', enabled: true })
    expect(
      Object.keys(
        getVideoDrmProviderFieldErrors('clearkey', { ...clearKey, name: ' ' }),
      ),
    ).toEqual(['name'])
  })
})

describe('the FairPlay certificate', () => {
  test('has the shape of an X.509 certificate', () => {
    expect(isX509Certificate(CERTIFICATE)).toBe(true)
  })

  test('is never a key, nor a cut or padded certificate', () => {
    for (const der of [PKCS8_KEY, PKCS1_KEY, SEC1_KEY, PUBLIC_KEY]) {
      expect(isX509Certificate(der)).toBe(false)
    }
    expect(isX509Certificate(CERTIFICATE.slice(0, -1))).toBe(false)
    expect(isX509Certificate(new Uint8Array([...CERTIFICATE, 0]))).toBe(false)
    expect(isX509Certificate(new Uint8Array())).toBe(false)
  })

  test('reads an uploaded .cer file as its base64', async () => {
    expect(await readCertificateFile(new Blob([CERTIFICATE]))).toBe(
      CERTIFICATE_BASE64,
    )
  })

  test('reads only the certificate of a PEM file, never a key beside it', async () => {
    const bundle =
      pem('PRIVATE KEY', PKCS8_KEY) + pem('CERTIFICATE', CERTIFICATE)
    expect(await readCertificateFile(new Blob([bundle]))).toBe(
      CERTIFICATE_BASE64,
    )
    expect(pemCertificate(bundle)).toBe(CERTIFICATE_BASE64)
  })

  test('refuses a key file, so its key never reaches the form', async () => {
    await expect(
      readCertificateFile(new Blob([pem('PRIVATE KEY', PKCS8_KEY)])),
    ).rejects.toThrow(NOT_A_CERTIFICATE)
    await expect(
      readCertificateFile(new Blob([pem('RSA PRIVATE KEY', PKCS1_KEY)])),
    ).rejects.toThrow(NOT_A_CERTIFICATE)
    await expect(readCertificateFile(new Blob([PKCS8_KEY]))).rejects.toThrow(
      NOT_A_CERTIFICATE,
    )
    expect(pemCertificate(pem('PRIVATE KEY', PKCS8_KEY))).toBeNull()
  })
})

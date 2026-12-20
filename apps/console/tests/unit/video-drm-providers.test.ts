import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  getVideoProviderFieldErrors,
  getVideoProviderForm,
  hasVideoProviderChanges,
  isVideoProviderEndpointChanged,
  stripPemArmour,
  toVideoProviderParams,
  type VideoProviderForm,
} from '@/lib/videos/drm-providers'

const SECRET =
  '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9' // pragma: allowlist secret
const IV = 'd58ce954203b7c9a9a9d467f59839249'

function provider(
  type: string,
  options: Record<string, unknown> = {},
): Models.VideoProvider {
  return {
    $id: `${type}-provider`,
    $createdAt: '',
    $updatedAt: '',
    name: type,
    provider: type,
    enabled: true,
    options,
  }
}

function form(patch: Partial<VideoProviderForm>): VideoProviderForm {
  return { ...getVideoProviderForm('widevine'), ...patch }
}

describe('Widevine provider form', () => {
  test('connects with the account name, signing key and IV', () => {
    const filled = form({ signer: 'widevine_test', secret: SECRET, iv: IV })
    expect(getVideoProviderFieldErrors('widevine', filled)).toEqual({})
    expect(toVideoProviderParams('widevine', filled)).toEqual({
      name: 'Widevine',
      enabled: true,
      signer: 'widevine_test',
      secret: SECRET,
      iv: IV,
    })
  })

  test('refuses a key or IV that is not hex of the right length', () => {
    const errors = getVideoProviderFieldErrors(
      'widevine',
      form({
        signer: 'widevine_test',
        secret: SECRET.slice(2),
        iv: 'zz' + IV.slice(2),
      }),
    )
    expect(Object.keys(errors).sort()).toEqual(['iv', 'secret'])
  })

  test('keeps the stored secrets when an update leaves them blank', () => {
    const stored = provider('widevine', { signer: 'widevine_test' })
    const update = {
      ...getVideoProviderForm('widevine', stored),
      name: 'Renamed',
    }
    expect(getVideoProviderFieldErrors('widevine', update, stored)).toEqual({})
    expect(toVideoProviderParams('widevine', update, stored)).toEqual({
      name: 'Renamed',
      enabled: true,
    })
  })

  test('asks for the secrets again when the license URL changes', () => {
    const stored = provider('widevine', {
      signer: 'widevine_test',
      endpoint: 'https://license.uat.widevine.com',
    })
    const moved = {
      ...getVideoProviderForm('widevine', stored),
      endpoint: 'https://license.widevine.com',
    }
    expect(isVideoProviderEndpointChanged(moved, stored)).toBe(true)
    expect(
      Object.keys(
        getVideoProviderFieldErrors('widevine', moved, stored),
      ).sort(),
    ).toEqual(['iv', 'secret'])
  })

  test('needs no secret to clear the license URL', () => {
    const stored = provider('widevine', {
      signer: 'widevine_test',
      endpoint: 'https://license.uat.widevine.com',
    })
    const cleared = {
      ...getVideoProviderForm('widevine', stored),
      endpoint: '',
    }
    expect(isVideoProviderEndpointChanged(cleared, stored)).toBe(false)
    expect(getVideoProviderFieldErrors('widevine', cleared, stored)).toEqual({})
    expect(toVideoProviderParams('widevine', cleared, stored)).toEqual({
      name: 'widevine',
      enabled: true,
      endpoint: '',
    })
  })

  test('takes a duration in whole seconds up to a year', () => {
    const base = { signer: 'widevine_test', secret: SECRET, iv: IV }
    expect(
      getVideoProviderFieldErrors(
        'widevine',
        form({ ...base, duration: '3600' }),
      ),
    ).toEqual({})
    expect(
      getVideoProviderFieldErrors(
        'widevine',
        form({ ...base, duration: '1.5' }),
      ).duration,
    ).toBeDefined()
    expect(
      getVideoProviderFieldErrors(
        'widevine',
        form({ ...base, duration: '31536001' }),
      ).duration,
    ).toBeDefined()
  })

  test('sees no change in an untouched update', () => {
    const stored = provider('widevine', {
      signer: 'widevine_test',
      duration: 60,
    })
    expect(
      hasVideoProviderChanges(
        'widevine',
        getVideoProviderForm('widevine', stored),
        stored,
      ),
    ).toBe(false)
  })
})

describe('PlayReady provider form', () => {
  const playready = (endpoint: string) => ({
    ...getVideoProviderForm('playready'),
    endpoint,
  })

  test('takes a license server URL that carries the content key', () => {
    const endpoint =
      'https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:base64},ckt:{type})'
    expect(
      getVideoProviderFieldErrors('playready', playready(endpoint)),
    ).toEqual({})
    expect(toVideoProviderParams('playready', playready(endpoint))).toEqual({
      name: 'PlayReady',
      enabled: true,
      endpoint,
    })
  })

  test('refuses a URL without the content key', () => {
    expect(
      getVideoProviderFieldErrors(
        'playready',
        playready('https://pr.example.com/?kid={kid}'),
      ).endpoint,
    ).toContain('{key:base64}')
  })

  test('refuses a placeholder the API does not fill', () => {
    expect(
      getVideoProviderFieldErrors(
        'playready',
        playready('https://pr.example.com/?key={key:base64}&iv={iv}'),
      ).endpoint,
    ).toContain('placeholders')
  })
})

describe('FairPlay provider form', () => {
  const fairplay = (patch: Partial<VideoProviderForm>) => ({
    ...getVideoProviderForm('fairplay'),
    endpoint: 'https://keys.example.com/fairplay',
    certificate: btoa('certificate'),
    secret: 'a'.repeat(32),
    ...patch,
  })

  test('connects with a certificate, key server and shared secret', () => {
    expect(getVideoProviderFieldErrors('fairplay', fairplay({}))).toEqual({})
  })

  test('refuses a short secret and a certificate that is not base64', () => {
    const errors = getVideoProviderFieldErrors(
      'fairplay',
      fairplay({ secret: 'short', certificate: 'not base64!' }),
    )
    expect(Object.keys(errors).sort()).toEqual(['certificate', 'secret'])
  })

  test('reads a pasted PEM certificate as its base64 body', () => {
    expect(
      stripPemArmour(
        '-----BEGIN CERTIFICATE-----\nAAAA\nBBBB\n-----END CERTIFICATE-----\n',
      ),
    ).toBe('AAAABBBB')
  })
})

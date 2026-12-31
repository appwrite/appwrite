import { describe, expect, test } from 'bun:test'
import { VideoProtection } from '@appwrite.io/console'
import {
  getLicensedVideoDrmSystems,
  getLicensingVideoDrmSystems,
  getProtectedOutputIssue,
  getVideoDrmProviderSystems,
  getVideoEncryption,
  getVideoOutputDrmSystems,
  isVideoProtected,
  readVideoDrmProviderOptions,
} from '@/lib/videos/drm'
import { groupReadyRenditionIds } from '@/lib/videos/preferred-playback-output'

const KEY_ID = '01234567-89ab-cdef-0123-456789abcdef'
const WIDEVINE =
  'https://tenant.drm-widevine-licensing.axprod.net/AcquireLicense'
const PLAYREADY =
  'https://tenant.drm-playready-licensing.axprod.net/AcquireLicense'
const FAIRPLAY =
  'https://tenant.drm-fairplay-licensing.axprod.net/AcquireLicense'

const axinom = (options: Record<string, unknown>) => ({
  provider: 'axinom',
  enabled: true,
  options,
})
const fairplayOnly = axinom({
  fairplayEndpoint: FAIRPLAY,
  fairplayCertificate: 'MIIB',
})
const clearKey = { provider: 'clearkey', enabled: true, options: {} }

/**
 * A protected video is encrypted per output with the schemes the API uses:
 * CMAF with cbcs, DASH with cenc. HLS is MPEG-TS, which neither covers.
 */
describe('protected outputs', () => {
  test('encrypts each output with its scheme', () => {
    expect(getVideoEncryption('cmaf')).toBe('cbcs')
    expect(getVideoEncryption('dash')).toBe('cenc')
    expect(getVideoEncryption('hls')).toBe('')
  })

  test('names the systems that play each output', () => {
    expect(getVideoOutputDrmSystems('cmaf')).toEqual([
      'widevine',
      'playready',
      'fairplay',
      'clearkey',
    ])
    expect(getVideoOutputDrmSystems('dash')).toEqual([
      'widevine',
      'playready',
      'clearkey',
    ])
    expect(getVideoOutputDrmSystems('hls')).toEqual([])
  })

  test('reads protection from the video', () => {
    expect(isVideoProtected({ protection: VideoProtection.Drm })).toBe(true)
    expect(isVideoProtected({ protection: VideoProtection.None })).toBe(false)
    expect(isVideoProtected(undefined)).toBe(false)
  })
})

/**
 * A provider is not a DRM system: it licenses the systems it is set up for,
 * as the API works them out (`Appwrite\Video\Provider::systems()`).
 */
describe('the systems a provider licenses', () => {
  test('Axinom licenses the systems it has a license service for', () => {
    expect(
      getVideoDrmProviderSystems(
        axinom({ widevineEndpoint: WIDEVINE, playreadyEndpoint: PLAYREADY }),
      ),
    ).toEqual(['widevine', 'playready'])
    expect(getVideoDrmProviderSystems(axinom({}))).toEqual([])
  })

  test('FairPlay needs its certificate as well as its license service', () => {
    expect(
      getVideoDrmProviderSystems(axinom({ fairplayEndpoint: FAIRPLAY })),
    ).toEqual([])
    expect(
      getVideoDrmProviderSystems(axinom({ fairplayCertificate: 'MIIB' })),
    ).toEqual([])
    expect(getVideoDrmProviderSystems(fairplayOnly)).toEqual(['fairplay'])
  })

  test('Clear Key licenses Clear Key, whatever its options say', () => {
    expect(
      getVideoDrmProviderSystems({
        provider: 'clearkey',
        options: { widevineEndpoint: WIDEVINE },
      }),
    ).toEqual(['clearkey'])
  })

  test('a type the Console does not know licenses nothing it can name', () => {
    expect(
      getVideoDrmProviderSystems({
        provider: 'appwrite',
        options: { widevineEndpoint: WIDEVINE },
      }),
    ).toEqual([])
  })
})

describe('licensed systems', () => {
  test('lists the licensed systems that play an output', () => {
    const providers = [
      axinom({
        widevineEndpoint: WIDEVINE,
        fairplayEndpoint: FAIRPLAY,
        fairplayCertificate: 'MIIB',
      }),
      clearKey,
    ]
    expect(getLicensedVideoDrmSystems(providers)).toEqual([
      'widevine',
      'fairplay',
      'clearkey',
    ])
    expect(getLicensingVideoDrmSystems('cmaf', providers)).toEqual([
      'widevine',
      'fairplay',
      'clearkey',
    ])
    expect(getLicensingVideoDrmSystems('dash', providers)).toEqual([
      'widevine',
      'clearkey',
    ])
  })

  test('FairPlay alone licenses CMAF but not DASH', () => {
    expect(getProtectedOutputIssue('cmaf', [fairplayOnly])).toBeNull()
    expect(getProtectedOutputIssue('dash', [fairplayOnly])).toBe('unlicensed')
  })

  test('a FairPlay service without its certificate licenses no output', () => {
    const providers = [axinom({ fairplayEndpoint: FAIRPLAY })]
    expect(getProtectedOutputIssue('cmaf', providers)).toBe('unlicensed')
  })

  test('ignores disabled providers', () => {
    const disabled = {
      ...axinom({ widevineEndpoint: WIDEVINE }),
      enabled: false,
    }
    expect(getLicensedVideoDrmSystems([disabled])).toEqual([])
    expect(getProtectedOutputIssue('dash', [disabled])).toBe('unlicensed')
  })

  test('refuses HLS whatever the providers', () => {
    const providers = [axinom({ widevineEndpoint: WIDEVINE })]
    expect(getProtectedOutputIssue('hls', providers)).toBe('unsupported')
    expect(getProtectedOutputIssue('hls', null)).toBe('unsupported')
  })

  test('leaves the decision to the API when the providers are unknown', () => {
    expect(getLicensedVideoDrmSystems(null)).toBeNull()
    expect(getLicensingVideoDrmSystems('cmaf', null)).toBeNull()
    expect(getProtectedOutputIssue('cmaf', null)).toBeNull()
  })

  // Another edition of Appwrite may offer provider types this Console has no
  // rule for. Calling their outputs unlicensed would block renditions the API
  // would make.
  test('leaves the decision to the API when an enabled provider is of a type it does not know', () => {
    const other = { provider: 'appwrite', enabled: true, options: {} }
    expect(getLicensedVideoDrmSystems([other])).toBeNull()
    expect(getProtectedOutputIssue('dash', [other])).toBeNull()
    expect(getProtectedOutputIssue('dash', [other, fairplayOnly])).toBeNull()
    expect(
      getLicensedVideoDrmSystems([{ ...other, enabled: false }, fairplayOnly]),
    ).toEqual(['fairplay'])
  })

  test('reads only the settings it knows from the free-form options', () => {
    expect(
      readVideoDrmProviderOptions({
        options: {
          communicationKeyId: KEY_ID,
          widevineEndpoint: WIDEVINE,
          playreadyEndpoint: '',
          duration: 3600,
          communicationKey: 'never returned',
        },
      }),
    ).toEqual({
      communicationKeyId: KEY_ID,
      widevineEndpoint: WIDEVINE,
      playreadyEndpoint: undefined,
      fairplayEndpoint: undefined,
      fairplayCertificate: undefined,
      duration: 3600,
    })
    expect(readVideoDrmProviderOptions({ options: undefined })).toEqual({
      communicationKeyId: undefined,
      widevineEndpoint: undefined,
      playreadyEndpoint: undefined,
      fairplayEndpoint: undefined,
      fairplayCertificate: undefined,
      duration: undefined,
    })
  })
})

describe('ready renditions of a protected video', () => {
  const rendition = (output: string, encryption: string, status = 'ready') => ({
    $id: `${output}-${encryption || 'clear'}`,
    output,
    status,
    encryption,
  })

  test('counts only the renditions encrypted for their output', () => {
    const renditions = [
      rendition('cmaf', 'cbcs'),
      rendition('dash', 'cenc'),
      rendition('cmaf', ''),
      rendition('hls', ''),
    ]
    expect(groupReadyRenditionIds(renditions, true)).toEqual({
      hls: [],
      dash: ['dash-cenc'],
      cmaf: ['cmaf-cbcs'],
    })
  })

  test('counts every ready rendition of a clear video', () => {
    expect(
      groupReadyRenditionIds([rendition('hls', ''), rendition('cmaf', '')]),
    ).toEqual({ hls: ['hls-clear'], dash: [], cmaf: ['cmaf-clear'] })
  })
})

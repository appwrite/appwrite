import { describe, expect, test } from 'bun:test'
import { VideoProtection } from '@appwrite.io/console'
import {
  getLicensingProviderTypes,
  getProtectedOutputIssue,
  getVideoEncryption,
  getVideoOutputDrmSystems,
  isVideoProtected,
  readVideoProviderOptions,
} from '@/lib/videos/drm'
import { groupReadyRenditionIds } from '@/lib/videos/preferred-playback-output'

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

describe('licensing providers', () => {
  const widevine = { provider: 'widevine', enabled: true }
  const fairplay = { provider: 'fairplay', enabled: true }
  const disabledPlayReady = { provider: 'playready', enabled: false }

  test('lists the enabled providers that license an output', () => {
    expect(getLicensingProviderTypes('cmaf', [widevine, fairplay])).toEqual([
      'widevine',
      'fairplay',
    ])
    expect(getLicensingProviderTypes('dash', [widevine, fairplay])).toEqual([
      'widevine',
    ])
  })

  test('FairPlay alone licenses CMAF but not DASH', () => {
    expect(getProtectedOutputIssue('cmaf', [fairplay])).toBeNull()
    expect(getProtectedOutputIssue('dash', [fairplay])).toBe('unlicensed')
  })

  test('ignores disabled providers', () => {
    expect(getProtectedOutputIssue('dash', [disabledPlayReady])).toBe(
      'unlicensed',
    )
  })

  test('refuses HLS whatever the providers', () => {
    expect(getProtectedOutputIssue('hls', [widevine])).toBe('unsupported')
    expect(getProtectedOutputIssue('hls', null)).toBe('unsupported')
  })

  test('leaves the decision to the API when the providers are unknown', () => {
    expect(getLicensingProviderTypes('cmaf', null)).toBeNull()
    expect(getProtectedOutputIssue('cmaf', null)).toBeNull()
  })

  test('reads only the settings it knows from the free-form options', () => {
    expect(
      readVideoProviderOptions({
        options: { signer: 'widevine_test', duration: 3600, secret: 'x' },
      }),
    ).toEqual({ signer: 'widevine_test', endpoint: undefined, duration: 3600 })
    expect(readVideoProviderOptions({ options: undefined })).toEqual({
      signer: undefined,
      endpoint: undefined,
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

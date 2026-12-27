import { afterAll, describe, expect, mock, test } from 'bun:test'
import * as actualSdk from '@/lib/appwrite/sdk'
import {
  getVideoFairPlayCertificateUrl,
  getVideoFairPlayPlayback,
  getVideoLicenseUrl,
} from '@/lib/videos/urls'

/**
 * License routes sit beside a protected video's DASH masters. They are POSTs,
 * which the SDK has no URL method for, so the Console derives them from the
 * master's URL and keeps its region host and project binding.
 */
describe('license URLs', () => {
  // Copy the real module now: the namespace import is live and points at the mock once it is set.
  const realSdk = { ...actualSdk }

  afterAll(() => {
    mock.module('@/lib/appwrite/sdk', () => realSdk)
  })

  // The SDK appends every client parameter, empty ones included.
  const master = (videoId: string, output: string, file = 'master.mpd') =>
    `https://fra.cloud.appwrite.io/v1/videos/${videoId}/outputs/${output}/${file}?project=keynotes&environment=&impersonateuserid=`

  mock.module('@/lib/appwrite/sdk', () => ({
    ...realSdk,
    sdk: {
      ...realSdk.sdk,
      forProject: () => ({
        videos: {
          getDashManifest: ({ videoId }: { videoId: string }) =>
            new URL(master(videoId, 'dash')),
          getCmafDashManifest: ({ videoId }: { videoId: string }) =>
            new URL(master(videoId, 'cmaf')),
          getCmafHlsManifest: ({ videoId }: { videoId: string }) =>
            new URL(master(videoId, 'cmaf', 'master.m3u8')),
          getHlsManifest: ({ videoId }: { videoId: string }) =>
            new URL(master(videoId, 'hls', 'master.m3u8')),
        },
      }),
    },
  }))

  test('points a system at the license route of its output', () => {
    expect(getVideoLicenseUrl('keynotes', 'launch', 'cmaf', 'widevine')).toBe(
      'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/widevine?project=keynotes',
    )
    expect(getVideoLicenseUrl('keynotes', 'launch', 'dash', 'playready')).toBe(
      'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/dash/licenses/playready?project=keynotes',
    )
  })

  test('serves the FairPlay certificate for CMAF', () => {
    expect(getVideoFairPlayCertificateUrl('keynotes', 'launch')).toBe(
      'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/fairplay/certificate?project=keynotes',
    )
  })

  test("plays FairPlay from CMAF's own HLS playlist, never the hls output", () => {
    const playback = getVideoFairPlayPlayback('keynotes', 'launch')
    expect(playback).toEqual({
      manifestUrl:
        'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/master.m3u8?project=keynotes',
      licenseUrl:
        'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/fairplay?project=keynotes',
      certificateUrl:
        'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/fairplay/certificate?project=keynotes',
    })
    for (const url of Object.values(playback)) {
      expect(url).not.toContain('/outputs/hls/')
    }
  })
})

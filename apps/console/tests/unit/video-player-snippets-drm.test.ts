import { describe, expect, test } from 'bun:test'
import {
  getPlayerCodeFiles,
  getPlayerFormats,
  PLAYERS,
} from '@/lib/videos/player-snippets'

const WIDEVINE =
  'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/widevine?project=keynotes'
const PLAYREADY =
  'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/licenses/playready?project=keynotes'
const MANIFEST =
  'https://fra.cloud.appwrite.io/v1/videos/launch/outputs/cmaf/master.mpd?project=keynotes'

/**
 * A protected video plays through its DASH manifests, which name every
 * system's license URL. The Install tab offers the players whose code sets up
 * DRM, and only those formats.
 */
describe('player code for a protected video', () => {
  test('offers only the DASH manifests', () => {
    expect(getPlayerFormats(PLAYERS.shaka, true)).toEqual(['dash', 'cmaf-dash'])
    expect(getPlayerFormats(PLAYERS.exoplayer, true)).toEqual([
      'dash',
      'cmaf-dash',
    ])
  })

  test('offers no format in a player without DRM', () => {
    expect(getPlayerFormats(PLAYERS.hlsjs, true)).toEqual([])
    expect(getPlayerFormats(PLAYERS.avplayer, true)).toEqual([])
  })

  test('keeps every format of a clear video', () => {
    expect(getPlayerFormats(PLAYERS.hlsjs, false)).toEqual(
      PLAYERS.hlsjs.formats,
    )
  })

  test('lists the license URLs in the Shaka code', () => {
    for (const framework of ['vanilla', 'react'] as const) {
      const [code] = getPlayerCodeFiles(
        'shaka',
        framework,
        MANIFEST,
        'cmaf-dash',
        {
          'com.widevine.alpha': WIDEVINE,
          'com.microsoft.playready': PLAYREADY,
        },
      ).filter((file) => file.label !== 'index.html')
      expect(code.code).toContain("'com.widevine.alpha':")
      expect(code.code).toContain(WIDEVINE)
      expect(code.code).toContain(PLAYREADY)
      expect(code.code.indexOf('player.configure')).toBeLessThan(
        code.code.indexOf('attach(video)'),
      )
    }
  })

  test('sets up Widevine in the ExoPlayer code', () => {
    const [activity] = getPlayerCodeFiles(
      'exoplayer',
      'views',
      MANIFEST,
      'cmaf-dash',
      {
        'com.widevine.alpha': WIDEVINE,
      },
    )
    expect(activity.code).toContain(
      'MediaItem.DrmConfiguration.Builder(C.WIDEVINE_UUID)',
    )
    expect(activity.code).toContain(`.setLicenseUri("${WIDEVINE}")`)
    expect(activity.code).toContain('import androidx.media3.common.C\n')
  })

  test('adds no DRM to the code of a clear video', () => {
    const [main] = getPlayerCodeFiles(
      'shaka',
      'vanilla',
      MANIFEST,
      'cmaf-dash',
    ).filter((file) => file.label !== 'index.html')
    expect(main.code).not.toContain('drm')
    const [compose] = getPlayerCodeFiles(
      'exoplayer',
      'compose',
      MANIFEST,
      'cmaf-dash',
    )
    expect(compose.code).not.toContain('DrmConfiguration')
  })
})

import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { fetchPublicManifestPlayback } from '@/lib/react-query/hooks/videos'

/**
 * A signed-out visitor may play a public video but not read its document, so
 * the player learns what is ready from the master manifests. A video encoded
 * only as CMAF or DASH has no HLS manifest: the next output has to be asked,
 * while a video the visitor may not play must not cost a request per output.
 */
const HLS_MASTER = `#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360
/v1/videos/v1/outputs/hls/renditions/h360/streams/0/playlist.m3u8?project=p
`
const CMAF_MASTER = `#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360
/v1/videos/v1/outputs/cmaf/renditions/c360/streams/0/playlist.m3u8?project=p
`
const DASH_MANIFEST = `<MPD><Period><AdaptationSet>
<Representation  id="0-d360" width="640" height="360">
<BaseURL>/v1/videos/v1/outputs/dash/renditions/d360/segments/</BaseURL>
</Representation></AdaptationSet></Period></MPD>`

type Answer = { status: number; body: string }

const ready = (body: string): Answer => ({ status: 200, body })
const refused = (type: string): Answer => ({
  status: 404,
  body: JSON.stringify({ type, code: 404, message: type }),
})
const NO_RENDITION = refused('video_rendition_not_found')
const NO_VIDEO = refused('video_not_found')

const asked: URL[] = []
const originalFetch = globalThis.fetch

/** Answers each master manifest by the output in its path. */
function answer(byOutput: Record<string, Answer>) {
  globalThis.fetch = (async (input: unknown) => {
    const url = new URL(String(input))
    asked.push(url)
    const output = url.pathname.split('/outputs/')[1]?.split('/')[0] ?? ''
    const { status, body } = byOutput[output] ?? NO_VIDEO
    return new Response(body, { status })
  }) as typeof fetch
}

const askedOutputs = () =>
  asked.map((url) => url.pathname.split('/outputs/')[1])

beforeEach(() => {
  asked.length = 0
})

afterEach(() => {
  globalThis.fetch = originalFetch
})

describe('fetchPublicManifestPlayback', () => {
  test('starts from HLS when it is ready, with one request', async () => {
    answer({ hls: ready(HLS_MASTER), cmaf: ready(CMAF_MASTER) })

    const playback = await fetchPublicManifestPlayback('p', 'v1')

    expect(playback?.renditions.map((r) => [r.$id, r.output])).toEqual([
      ['h360', 'hls'],
    ])
    expect(askedOutputs()).toEqual(['hls/master.m3u8'])
  })

  test('plays a video that is encoded only as CMAF', async () => {
    answer({ hls: NO_RENDITION, cmaf: ready(CMAF_MASTER) })

    const playback = await fetchPublicManifestPlayback('p', 'v1')

    expect(playback?.renditions.map((r) => [r.$id, r.output])).toEqual([
      ['c360', 'cmaf'],
    ])
    expect(askedOutputs()).toEqual(['hls/master.m3u8', 'cmaf/master.m3u8'])
  })

  test('plays a video that is encoded only as DASH', async () => {
    answer({
      hls: NO_RENDITION,
      cmaf: NO_RENDITION,
      dash: ready(DASH_MANIFEST),
    })

    const playback = await fetchPublicManifestPlayback('p', 'v1')

    expect(playback?.renditions.map((r) => [r.$id, r.output])).toEqual([
      ['d360', 'dash'],
    ])
    expect(askedOutputs()).toEqual([
      'hls/master.m3u8',
      'cmaf/master.m3u8',
      'dash/master.mpd',
    ])
  })

  test('has nothing to play when no output is ready', async () => {
    answer({ hls: NO_RENDITION, cmaf: NO_RENDITION, dash: NO_RENDITION })

    expect(await fetchPublicManifestPlayback('p', 'v1')).toBeNull()
    expect(asked).toHaveLength(3)
  })

  test('stops at the first answer for a video the visitor may not play', async () => {
    answer({ hls: NO_VIDEO, cmaf: ready(CMAF_MASTER) })

    expect(await fetchPublicManifestPlayback('p', 'v1')).toBeNull()
    expect(askedOutputs()).toEqual(['hls/master.m3u8'])
  })

  test('stops when a manifest fails without saying why', async () => {
    answer({ hls: { status: 500, body: 'upstream error' } })

    expect(await fetchPublicManifestPlayback('p', 'v1')).toBeNull()
    expect(asked).toHaveLength(1)
  })

  test('asks as a visitor, without the admin mode of the Console client', async () => {
    answer({ hls: NO_RENDITION, cmaf: NO_RENDITION, dash: NO_RENDITION })

    await fetchPublicManifestPlayback('p', 'v1')

    expect(asked.map((url) => url.searchParams.get('mode'))).toEqual([
      null,
      null,
      null,
    ])
  })
})

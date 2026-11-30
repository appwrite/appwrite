import { describe, expect, test } from 'bun:test'
import { VideoOutput } from '@appwrite.io/console'
import {
  groupReadyRenditionIds,
  resolvePreferredPlaybackOutput,
} from '@/lib/videos/preferred-playback-output'
import {
  PUBLIC_PLAYBACK_OUTPUTS,
  parseDashManifestRenditions,
  parseHlsMasterRenditions,
  publicManifestPlayback,
} from '@/lib/videos/public-manifest-playback'

const MASTER = `#EXTM3U
#EXT-X-VERSION:4
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="group_audio",NAME="Audio 0",AUTOSELECT=YES,URI="/v1/videos/v1/outputs/hls/renditions/r360/streams/0/playlist.m3u8?project=p"


#EXT-X-STREAM-INF:BANDWIDTH=769296,RESOLUTION=640x360,NAME="640X360@896",CODECS="avc1.64001f,mp4a.40.2",AUDIO="group_audio"
/v1/videos/v1/outputs/hls/renditions/r360/streams/1/playlist.m3u8?project=p
#EXT-X-STREAM-INF:BANDWIDTH=2139816,RESOLUTION=1280x720,NAME="1280X720@2928",CODECS="avc1.640020,mp4a.40.2",AUDIO="group_audio"
/v1/videos/v1/outputs/hls/renditions/r720/streams/1/playlist.m3u8?project=p
`

// CMAF's master.m3u8 is the same kind of playlist, under its own output path.
const CMAF_MASTER = `#EXTM3U
#EXT-X-VERSION:4
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="group_audio",NAME="Audio 1",AUTOSELECT=YES,URI="/v1/videos/v1/outputs/cmaf/renditions/c360/streams/1/playlist.m3u8?project=p"
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,NAME="640X360@896",CODECS="avc1.64001e,mp4a.40.2",AUDIO="group_audio"
/v1/videos/v1/outputs/cmaf/renditions/c360/streams/0/playlist.m3u8?project=p
#EXT-X-STREAM-INF:BANDWIDTH=2800000,RESOLUTION=1280x720,NAME="1280X720@2928",CODECS="avc1.64001f,mp4a.40.2",AUDIO="group_audio"
/v1/videos/v1/outputs/cmaf/renditions/c720/streams/0/playlist.m3u8?project=p
`

// The shape the API writes: a representation per stream, each with the
// BaseURL of its rendition. The audio one has no picture size.
const DASH_MANIFEST = `<?xml version="1.0" encoding="utf-8"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static">
    <Period id="0" start="PT0.0S">
        <AdaptationSet  id="0" contentType="video" startWithSAP="1" segmentAlignment="true">
                <Representation  id="0-d360" mimeType="video/mp4" codecs="avc1.64001e" bandwidth="800000" width="640" height="360" sar="1:1">
            <BaseURL>/v1/videos/v1/outputs/dash/renditions/d360/segments/</BaseURL>
                        <SegmentList timescale="12288" startNumber="1">
            <Initialization sourceURL="init?project=p"/>
                        </SegmentList>
                </Representation>
                <Representation  id="0-d720" mimeType="video/mp4" codecs="avc1.64001f" bandwidth="2800000" width="1280" height="720" sar="1:1">
            <BaseURL>/v1/videos/v1/outputs/dash/renditions/d720/segments/</BaseURL>
                </Representation>
        </AdaptationSet>
        <AdaptationSet  id="1" contentType="audio" startWithSAP="1" segmentAlignment="true">
                <Representation  id="1-d360" mimeType="audio/mp4" codecs="mp4a.40.2" bandwidth="128000" audioSamplingRate="48000">
            <BaseURL>/v1/videos/v1/outputs/dash/renditions/d360/segments/</BaseURL>
                </Representation>
        </AdaptationSet>
    </Period>
</MPD>
`

describe('parseHlsMasterRenditions', () => {
  test('lists each rendition with its resolution, largest first', () => {
    expect(parseHlsMasterRenditions(MASTER)).toEqual([
      { $id: 'r720', width: 1280, height: 720 },
      { $id: 'r360', width: 640, height: 360 },
    ])
  })

  test('ignores audio-only entries and an empty playlist', () => {
    expect(parseHlsMasterRenditions('#EXTM3U\n#EXT-X-VERSION:4\n')).toEqual([])
  })

  test('keeps a stream without a resolution at zero size', () => {
    const manifest = `#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=96000,CODECS="mp4a.40.2"
/v1/videos/v1/outputs/hls/renditions/audio/streams/0/playlist.m3u8`
    expect(parseHlsMasterRenditions(manifest)).toEqual([
      { $id: 'audio', width: 0, height: 0 },
    ])
  })
})

describe('publicManifestPlayback', () => {
  test('builds a playable video from the largest rendition', () => {
    const playback = publicManifestPlayback('v1', MASTER)
    expect(playback?.video.$id).toBe('v1')
    expect(playback?.video.width).toBe(1280)
    expect(playback?.video.height).toBe(720)
    expect(
      playback?.renditions.map((r) => [r.$id, r.output, r.status]),
    ).toEqual([
      ['r720', 'hls', 'ready'],
      ['r360', 'hls', 'ready'],
    ])
  })

  test('returns null when no rendition is ready', () => {
    expect(publicManifestPlayback('v1', '#EXTM3U\n')).toBeNull()
  })

  test('marks renditions from the CMAF master as CMAF', () => {
    const playback = publicManifestPlayback('v1', CMAF_MASTER, VideoOutput.Cmaf)
    expect(playback?.video.width).toBe(1280)
    expect(
      playback?.renditions.map((r) => [r.$id, r.output, r.status]),
    ).toEqual([
      ['c720', 'cmaf', 'ready'],
      ['c360', 'cmaf', 'ready'],
    ])
  })

  test('reads a DASH manifest for the DASH output', () => {
    const playback = publicManifestPlayback(
      'v1',
      DASH_MANIFEST,
      VideoOutput.Dash,
    )
    expect(playback?.video.height).toBe(720)
    expect(
      playback?.renditions.map((r) => [r.$id, r.output, r.status]),
    ).toEqual([
      ['d720', 'dash', 'ready'],
      ['d360', 'dash', 'ready'],
    ])
  })

  test('returns null for a DASH manifest with no representation', () => {
    expect(
      publicManifestPlayback(
        'v1',
        '<MPD><Period></Period></MPD>',
        VideoOutput.Dash,
      ),
    ).toBeNull()
  })
})

describe('parseDashManifestRenditions', () => {
  test('lists each rendition once with its picture size, largest first', () => {
    expect(parseDashManifestRenditions(DASH_MANIFEST)).toEqual([
      { $id: 'd720', width: 1280, height: 720 },
      { $id: 'd360', width: 640, height: 360 },
    ])
  })

  test('keeps an audio-only rendition at zero size', () => {
    const manifest = `<MPD><Period><AdaptationSet contentType="audio">
<Representation id="0-audio" mimeType="audio/mp4" bandwidth="128000">
<BaseURL>/v1/videos/v1/outputs/dash/renditions/audio/segments/</BaseURL>
</Representation></AdaptationSet></Period></MPD>`
    expect(parseDashManifestRenditions(manifest)).toEqual([
      { $id: 'audio', width: 0, height: 0 },
    ])
  })

  test('skips a representation that names no rendition', () => {
    const manifest = `<MPD><Period><AdaptationSet>
<Representation id="0" width="640" height="360"></Representation>
</AdaptationSet></Period></MPD>`
    expect(parseDashManifestRenditions(manifest)).toEqual([])
  })
})

describe('PUBLIC_PLAYBACK_OUTPUTS', () => {
  test('is tried in the order the player prefers an output', () => {
    // With every output from a point in the list ready, the player picks the
    // first of them: a visitor then starts on the output a member would.
    PUBLIC_PLAYBACK_OUTPUTS.forEach((output, index) => {
      const ready = PUBLIC_PLAYBACK_OUTPUTS.slice(index).map((later) => ({
        $id: later,
        output: later,
        status: 'ready',
      }))
      expect(
        resolvePreferredPlaybackOutput(groupReadyRenditionIds(ready)),
      ).toBe(output)
    })
  })
})

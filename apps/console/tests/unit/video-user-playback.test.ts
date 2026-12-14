import { afterEach, describe, expect, test } from 'bun:test'
import {
  fetchPublicHlsPlayback,
  fetchUserPlayback,
} from '@/lib/react-query/hooks/videos'
import { videoStreamRequest } from '@/lib/videos/video-stream-access'

const PROJECT_ID = 'project1'
const VIDEO_ID = 'video1'
const JWT = 'app.user.jwt'

const RENDITIONS = [{ $id: 'rendition1', output: 'cmaf', status: 'ready' }]
const VIDEO = {
  $id: VIDEO_ID,
  name: 'Private clip',
  width: 1280,
  height: 720,
  renditions: RENDITIONS,
}

type Call = { url: URL; init: RequestInit }

const realFetch = globalThis.fetch

/** Answers every request from `respond`, and records each one. */
function serve(respond: (url: URL) => Response): Call[] {
  const calls: Call[] = []
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = new URL(input instanceof Request ? input.url : String(input))
    calls.push({ url, init: init ?? {} })
    return respond(url)
  }) as typeof fetch
  return calls
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  })

/** The API for a private video only the JWT's user can read. */
function privateVideo(url: URL, init: RequestInit = {}): Response {
  const headers = (init.headers ?? {}) as Record<string, string>
  if (headers['X-Appwrite-JWT'] !== JWT) {
    return json(404, { code: 404, type: 'video_not_found', message: '' })
  }
  if (url.pathname.endsWith(`/videos/${VIDEO_ID}`)) return json(200, VIDEO)
  return json(404, { code: 404, type: 'general_route_not_found', message: '' })
}

function header(call: Call, name: string): string | undefined {
  return ((call.init.headers ?? {}) as Record<string, string>)[name]
}

afterEach(() => {
  globalThis.fetch = realFetch
})

describe('videoStreamRequest', () => {
  test('sends a JWT in its header, without cookies', () => {
    expect(videoStreamRequest(JWT)).toEqual({
      credentials: 'omit',
      headers: { 'X-Appwrite-JWT': JWT },
    })
  })

  test('sends cookies when there is no JWT', () => {
    expect(videoStreamRequest(null)).toEqual({
      credentials: 'include',
      headers: {},
    })
    expect(videoStreamRequest('')).toEqual({
      credentials: 'include',
      headers: {},
    })
  })
})

describe('fetchUserPlayback', () => {
  test('reads a private video as the user its JWT names', async () => {
    const calls: Call[] = []
    globalThis.fetch = (async (
      input: RequestInfo | URL,
      init?: RequestInit,
    ) => {
      const url = new URL(String(input))
      calls.push({ url, init: init ?? {} })
      return privateVideo(url, init)
    }) as typeof fetch

    const playback = await fetchUserPlayback(PROJECT_ID, VIDEO_ID, JWT)

    expect(playback.video.$id).toBe(VIDEO_ID)
    expect(playback.renditions.map((rendition) => rendition.$id)).toEqual([
      'rendition1',
    ])
    // Nested renditions come from get video; no listRenditions call.
    expect(calls).toHaveLength(1)
    expect(calls[0].url.pathname.endsWith(`/videos/${VIDEO_ID}`)).toBe(true)
    expect(header(calls[0], 'X-Appwrite-JWT')).toBe(JWT)
    expect(header(calls[0], 'X-Appwrite-Project')).toBe(PROJECT_ID)
    // As the app's user, never the Console: no admin mode and no cookies.
    expect(header(calls[0], 'X-Appwrite-Mode')).toBeUndefined()
    expect(calls[0].url.searchParams.get('mode')).toBeNull()
    expect(calls[0].init.credentials).toBe('omit')
  })

  test('is refused without the JWT', async () => {
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) =>
      privateVideo(new URL(String(input)), init)) as typeof fetch

    await expect(fetchUserPlayback(PROJECT_ID, VIDEO_ID)).rejects.toThrow()
  })
})

describe('fetchPublicHlsPlayback', () => {
  test('reads the video as a visitor when there is no HLS playlist', async () => {
    const calls = serve((url) => {
      if (url.pathname.endsWith('/master.m3u8')) {
        return json(404, { code: 404, type: 'video_rendition_not_found' })
      }
      if (url.pathname.endsWith(`/videos/${VIDEO_ID}`)) return json(200, VIDEO)
      return json(404, { code: 404, type: 'general_route_not_found', message: '' })
    })

    const playback = await fetchPublicHlsPlayback(PROJECT_ID, VIDEO_ID)

    expect(playback?.video.$id).toBe(VIDEO_ID)
    expect(playback?.renditions).toHaveLength(1)
    // Master playlist, then get video with nested renditions. Visitor only.
    expect(calls).toHaveLength(2)
    for (const call of calls) {
      expect(call.init.credentials).toBe('omit')
      expect(call.url.searchParams.get('mode')).toBeNull()
      expect(header(call, 'X-Appwrite-Mode')).toBeUndefined()
      expect(header(call, 'X-Appwrite-JWT')).toBeUndefined()
    }
  })

  test('is null when a visitor cannot read the video', async () => {
    serve(() => json(404, { code: 404, type: 'video_not_found', message: '' }))

    expect(await fetchPublicHlsPlayback(PROJECT_ID, VIDEO_ID)).toBeNull()
  })
})

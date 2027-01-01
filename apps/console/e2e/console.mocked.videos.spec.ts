import { readFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { gunzipSync } from 'node:zlib'
import type { Locator, Page, Request, Route } from '@playwright/test'
import {
  VideoCaptionStatus,
  VideoCodecId,
  VideoOutput,
  VideoRenditionStatus,
  VideoTimelineStatus,
  type Models,
} from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * The Videos pages against the Videos API as the server returns it: profiles
 * listed across codecs, codecs with the outputs they support, captions
 * with a processing status, and a thumbnail timeline whose cues point at
 * `thumbnails/{id}`. The Appwrite API is mocked at the network layer and the
 * real console pages are asserted.
 */

const NOW = '2026-11-18T09:30:00.000+00:00'

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'buckets.read',
  'buckets.write',
  'videos.read',
  'videos.write',
  'project.videos.profiles.read',
  'project.videos.profiles.write',
] satisfies Models.Roles['scopes']

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Halden Media',
  billingPlan: 'tier-0',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'
const VIDEO_ID = 'video000000000000000001'
const THUMBNAIL_ID = 'thumb000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Keynotes',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
  services: [],
  authMethods: [],
}

const VIDEO = {
  $id: VIDEO_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  $permissions: [],
  bucketId: 'media',
  fileId: 'file000000000000000001',
  name: 'Launch keynote',
  size: 52_428_800,
  format: 'mp4',
  duration: 10_000,
  width: 1920,
  height: 1080,
  aspectRatio: '16:9',
  videoCodec: 'h264',
  videoFormat: 'AVC',
  videoFormatProfile: 'High',
  videoBitRate: 4500,
  videoFrameRate: 30,
  videoFrameRateMode: 'CFR',
  audioCodec: 'aac',
  audioFormat: 'AAC',
  audioBitRate: 128,
  audioSampleRate: 48000,
  timelineStatus: VideoTimelineStatus.Ready,
  timelineError: '',
  renditions: [],
} satisfies Models.Video

/** Values of a `Query.equal('codec', [...])`; the SDK sends `queries[0]`, `queries[1]`, … */
function codecFilter(url: URL): string[] | undefined {
  return [...url.searchParams]
    .filter(([key]) => key.startsWith('queries['))
    .map(([, query]) => JSON.parse(query))
    .find((query) => query.method === 'equal' && query.attribute === 'codec')
    ?.values
}

const CODECS = [
  {
    $id: 'h264',
    name: 'H.264',
    outputs: [VideoOutput.Hls, VideoOutput.Dash, VideoOutput.Cmaf],
  },
  { $id: 'vp9', name: 'VP9', outputs: [VideoOutput.Dash] },
] satisfies Models.VideoCodec[]

const PROFILES = [
  {
    $id: 'profile00000000000000001',
    $createdAt: NOW,
    $updatedAt: NOW,
    name: '720p',
    codec: VideoCodecId.H264,
    width: 1280,
    height: 720,
    videoBitRate: 2500000,
    audioBitRate: 128000,
  },
  {
    $id: 'profile00000000000000002',
    $createdAt: NOW,
    $updatedAt: NOW,
    name: 'Archive VP9',
    codec: VideoCodecId.Vp9,
    width: 1920,
    height: 1080,
    videoBitRate: 4000000,
    audioBitRate: 128000,
  },
] satisfies Models.VideoProfile[]

const RENDITIONS = [
  {
    $id: 'rendition000000000000001',
    $createdAt: NOW,
    $updatedAt: NOW,
    videoId: VIDEO_ID,
    profileId: PROFILES[0].$id,
    name: '720p',
    startedAt: NOW,
    endedAt: NOW,
    width: 1280,
    height: 720,
    videoBitRate: 2500000,
    audioBitRate: 128000,
    targetDuration: 6,
    status: VideoRenditionStatus.Ready,
    error: '',
    progress: 100,
    output: VideoOutput.Cmaf,
    codec: VideoCodecId.H264,
    size: 0,
  },
] satisfies Models.VideoRendition[]

const CAPTION_ERROR = 'Caption file is not valid WebVTT or SubRip.'

const CAPTIONS = [
  {
    $id: 'caption00000000000000001',
    $createdAt: NOW,
    $updatedAt: NOW,
    videoId: VIDEO_ID,
    bucketId: 'media',
    fileId: 'file000000000000000002',
    name: 'English',
    language: 'eng',
    default: true,
    embedded: false,
    targetDuration: 6,
    status: VideoCaptionStatus.Ready,
    error: '',
    size: 0,
  },
  {
    $id: 'caption00000000000000002',
    $createdAt: NOW,
    $updatedAt: NOW,
    videoId: VIDEO_ID,
    bucketId: 'media',
    fileId: 'file000000000000000003',
    name: 'Hebrew',
    language: 'heb',
    default: false,
    embedded: false,
    targetDuration: 6,
    status: VideoCaptionStatus.Error,
    error: CAPTION_ERROR,
    size: 0,
  },
] satisfies Models.VideoCaption[]

/** As the server sends it: relative cues on the timeline URL, carrying `project`. */
const TIMELINE = `WEBVTT

00:00:00.000 --> 00:00:05.000
thumbnails/${THUMBNAIL_ID}?project=${PROJECT_ID}#xywh=0,0,160,90

00:00:05.000 --> 00:00:10.000
thumbnails/${THUMBNAIL_ID}?project=${PROJECT_ID}#xywh=160,0,160,90
`

/** Files under `fixtures/videos`, made with ffmpeg. */
const fixture = (name: string) =>
  readFileSync(new URL(`./fixtures/videos/${name}`, import.meta.url))

/** 320×90 sprite sheet: a red frame, then a blue frame (the two cues). */
const THUMBNAIL = fixture('sprite.png')

/** One second of 96×54 VP9 in fMP4 HLS (the test browser has no H.264). */
const STREAM: Record<string, { body: Buffer; type: string }> = {
  'master.m3u8': {
    body: fixture('stream.m3u8'),
    type: 'application/vnd.apple.mpegurl',
  },
  // The HLS output as the server writes it: a master playlist naming the
  // rendition's playlist by an absolute path that carries the project.
  'hls/master.m3u8': {
    body: Buffer.from(`#EXTM3U
#EXT-X-VERSION:7
#EXT-X-STREAM-INF:BANDWIDTH=30000,RESOLUTION=96x54,NAME="96X54@30",CODECS="vp09.00.10.08"
/v1/videos/${VIDEO_ID}/outputs/hls/renditions/${RENDITIONS[0].$id}/streams/0/playlist.m3u8?project=${PROJECT_ID}
`),
    type: 'application/x-mpegurl',
  },
  'playlist.m3u8': {
    body: fixture('stream.m3u8'),
    type: 'application/x-mpegurl',
  },
  // The same two files as a DASH presentation.
  'master.mpd': {
    body: Buffer.from(`<?xml version="1.0" encoding="utf-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-main:2011" type="static" mediaPresentationDuration="PT1S" minBufferTime="PT1S">
  <Period id="0" start="PT0S">
    <AdaptationSet id="0" contentType="video">
      <Representation id="0" mimeType="video/mp4" codecs="vp09.00.10.08" bandwidth="30000" width="96" height="54">
        <SegmentList timescale="1000" duration="1000">
          <Initialization sourceURL="init.mp4"/>
          <SegmentURL media="segment0.m4s"/>
        </SegmentList>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>`),
    type: 'application/dash+xml',
  },
  'init.mp4': { body: fixture('init.mp4'), type: 'video/mp4' },
  'segment0.m4s': { body: fixture('segment0.m4s'), type: 'video/iso.segment' },
  // One second of Opus in fMP4, for a stream with audio.
  'audio-init.mp4': { body: fixture('audio-init.mp4'), type: 'audio/mp4' },
  'audio-segment0.m4s': {
    body: fixture('audio-segment0.m4s'),
    type: 'video/iso.segment',
  },
}

type AudioTrack = { language: string; label?: string }

/**
 * A DASH presentation shaped as the server writes one for two renditions of a
 * source with several audio tracks: the video renditions in one set, and a set
 * for each audio track, titled when its language does not single it out. Here
 * track `n` keeps its files under `audio{n}/`, so a request names its track.
 */
function audioTracksMpd(tracks: AudioTrack[]): string {
  const audio = tracks.map(
    (
      track,
      index,
    ) => `<AdaptationSet id="${index + 1}" contentType="audio" lang="${track.language}">
      ${track.label ? `<Label>${track.label}</Label>` : ''}
      <Representation id="a${index}" mimeType="audio/mp4" codecs="opus" bandwidth="16000" audioSamplingRate="48000">
        <BaseURL>audio${index}/</BaseURL>
        <SegmentList timescale="1000" duration="1000">
          <Initialization sourceURL="audio-init.mp4"/>
          <SegmentURL media="audio-segment0.m4s"/>
        </SegmentList>
      </Representation>
    </AdaptationSet>`,
  )
  return `<?xml version="1.0" encoding="utf-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-main:2011" type="static" mediaPresentationDuration="PT1S" minBufferTime="PT1S">
  <Period id="0" start="PT0S">
    <AdaptationSet id="0" contentType="video">
      <Representation id="v0" mimeType="video/mp4" codecs="vp09.00.10.08" bandwidth="30000" width="96" height="54">
        <SegmentList timescale="1000" duration="1000">
          <Initialization sourceURL="init.mp4"/>
          <SegmentURL media="segment0.m4s"/>
        </SegmentList>
      </Representation>
      <Representation id="v1" mimeType="video/mp4" codecs="vp09.00.10.08" bandwidth="90000" width="192" height="108">
        <SegmentList timescale="1000" duration="1000">
          <Initialization sourceURL="init.mp4"/>
          <SegmentURL media="segment0.m4s"/>
        </SegmentList>
      </Representation>
    </AdaptationSet>
    ${audio.join('\n    ')}
  </Period>
</MPD>`
}

/** The file a stream request is for, by its output's own name first (`hls/master.m3u8`). */
function streamFile(url: URL) {
  const parts = url.pathname.split('/')
  return STREAM[parts.slice(-2).join('/')] ?? STREAM[parts.pop() ?? '']
}

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  const origin = request.headers()['origin'] ?? 'http://localhost:4173'
  const requested = request.headers()['access-control-request-headers']
  return {
    'access-control-allow-origin': origin,
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      requested ??
      'content-type,x-appwrite-project,x-appwrite-response-format,x-appwrite-mode',
  }
}

type Calls = {
  profileLists: URL[]
  profileCreates: Request[]
  thumbnails: URL[]
  bucketLists: URL[]
  sourceViews: URL[]
  manifests: URL[]
  videoUpdates: Record<string, unknown>[]
}

/** A preset the mocked server refuses, to cover a partly failed batch. */
const REJECTED_PRESET = '1440p'

/**
 * Who is behind the page, as the API answers them. Each answer below was read
 * off a local instance.
 * - `member`: a project member. Admin mode reads everything.
 * - `other`: signed in to the Console with an account that is not a member of
 *   the project. Admin mode is refused, even for a public video.
 * - `guest`: no session. Admin mode reads as a visitor does, and nothing of
 *   the Console's own is readable.
 *
 * Without admin mode every reader is a visitor, session or not: a video that
 * grants read to Any is read, and any other is answered as not found.
 */
type Viewer = 'member' | 'other' | 'guest'

const USER_UNAUTHORIZED = {
  message:
    'The current user is not authorized to perform the requested action.',
  code: 401,
  type: 'user_unauthorized',
  version: '1.0',
}
const SCOPE_UNAUTHORIZED = {
  message: 'User (role: guests) missing scopes.',
  code: 401,
  type: 'general_unauthorized_scope',
  version: '1.0',
}
const VIDEO_NOT_FOUND = {
  message: 'Video with the requested ID could not be found.',
  code: 404,
  type: 'video_not_found',
  version: '1.0',
}
const RENDITION_NOT_FOUND = {
  message: 'Video rendition with the requested ID could not be found.',
  code: 404,
  type: 'video_rendition_not_found',
  version: '1.0',
}

/** The API's refusal of a read of the video, or null when `viewer` may read it. */
function refuseVideoRead(
  viewer: Viewer,
  admin: boolean,
  video: Models.Video,
): typeof USER_UNAUTHORIZED | null {
  if (admin && viewer === 'member') return null
  if (admin && viewer === 'other') return USER_UNAUTHORIZED
  return video.$permissions.includes('read("any")') ? null : VIDEO_NOT_FOUND
}

/**
 * Every `/v1` call, on any region host, is answered here; the app itself is
 * served live. Without a `viewer` the video is private and its reader a
 * project member: only admin mode reaches its streams.
 */
async function mockAppwriteApi(
  page: Page,
  video: Models.Video = VIDEO,
  renditions: Models.VideoRendition[] = RENDITIONS,
  profiles: Models.VideoProfile[] = PROFILES,
  servePlayableStream = false,
  visitorStatus: 401 | 404 = 404,
  viewer?: Viewer,
): Promise<Calls> {
  const profileStore = [...profiles]
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
  const calls: Calls = {
    profileLists: [],
    profileCreates: [],
    thumbnails: [],
    bucketLists: [],
    sourceViews: [],
    manifests: [],
    videoUpdates: [],
  }

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    if (!apiPath || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    const method = request.method()

    if (viewer) {
      const admin =
        url.searchParams.get('mode') === 'admin' ||
        (await request.headerValue('x-appwrite-mode')) === 'admin'
      const videoRead =
        method === 'GET' &&
        (apiPath === `/videos/${VIDEO_ID}` ||
          apiPath.startsWith(`/videos/${VIDEO_ID}/`))
      if (videoRead) {
        const refusal = refuseVideoRead(viewer, admin, video)
        if (refusal) {
          // A refused stream request is still one the page made.
          if (apiPath.includes('/outputs/')) calls.manifests.push(url)
          return json(refusal.code, refusal)
        }
      } else if (viewer === 'guest') {
        return json(401, SCOPE_UNAUTHORIZED)
      } else if (
        viewer === 'other' &&
        (apiPath === '/project' || apiPath.includes(`/projects/${PROJECT_ID}`))
      ) {
        return json(401, USER_UNAUTHORIZED)
      }
    }

    if (apiPath === '/videos/codecs') {
      return json(200, { total: CODECS.length, codecs: CODECS })
    }
    if (apiPath === '/project/videos/profiles' && method === 'GET') {
      calls.profileLists.push(url)
      // The API lists every codec; the Console filters with `Query.equal('codec', [...])`.
      const codecs = codecFilter(url)
      const listed = codecs
        ? profileStore.filter((profile) => codecs.includes(profile.codec))
        : profileStore
      return json(200, { total: listed.length, profiles: listed })
    }
    if (apiPath === '/project/videos/profiles' && method === 'POST') {
      calls.profileCreates.push(request)
      const body = request.postDataJSON() as Record<string, unknown>
      if (body.name === REJECTED_PRESET) {
        return json(409, {
          message: 'Profile already exists.',
          code: 409,
          type: 'video_profile_already_exists',
          version: '1.0',
        })
      }
      const created = {
        ...PROFILES[0],
        $id: `profile${String(profileStore.length + 1).padStart(17, '0')}`,
        ...body,
      } as Models.VideoProfile
      profileStore.push(created)
      return json(201, created)
    }
    if (apiPath === '/videos') {
      return json(200, { total: 1, videos: [video] })
    }
    if (apiPath === `/videos/${VIDEO_ID}` && method !== 'GET') {
      const body = request.postDataJSON() as Record<string, unknown>
      calls.videoUpdates.push(body)
      video = {
        ...video,
        // PATCH: only the passed fields change.
        name: body.name === undefined ? video.name : String(body.name),
        $permissions: (body.permissions as string[]) ?? video.$permissions,
      }
      return json(200, video)
    }
    if (apiPath === `/videos/${VIDEO_ID}`) return json(200, video)
    if (apiPath === `/videos/${VIDEO_ID}/renditions`) {
      return json(200, { total: renditions.length, renditions })
    }
    if (apiPath === `/videos/${VIDEO_ID}/captions`) {
      return json(200, { total: CAPTIONS.length, captions: CAPTIONS })
    }
    if (apiPath === `/videos/${VIDEO_ID}/timeline`) {
      if (video.timelineStatus !== 'ready') {
        return json(404, {
          message: 'Video timelines not found.',
          code: 404,
          type: 'video_timelines_not_found',
          version: '1.0',
        })
      }
      return route.fulfill({
        status: 200,
        headers: { ...headers, 'content-type': 'text/vtt' },
        body: TIMELINE,
      })
    }
    if (apiPath === `/videos/${VIDEO_ID}/thumbnails/${THUMBNAIL_ID}`) {
      calls.thumbnails.push(url)
      return route.fulfill({
        status: 200,
        headers: { ...headers, 'content-type': 'image/png' },
        body: THUMBNAIL,
      })
    }

    if (apiPath.startsWith(`/videos/${VIDEO_ID}/outputs/`)) {
      calls.manifests.push(url)
      // Without a viewer the video is private: a visitor's request is refused
      // as not found.
      if (!viewer && url.searchParams.get('mode') !== 'admin') {
        return visitorStatus === 401
          ? json(401, {
              message: 'The current user is not authorized.',
              code: 401,
              type: 'general_unauthorized_scope',
              version: '1.0',
            })
          : json(404, VIDEO_NOT_FOUND)
      }
      // An output with no ready rendition has no manifest.
      const output = apiPath.split('/')[4]
      const ready = renditions.some(
        (rendition) =>
          rendition.output === output &&
          rendition.status === VideoRenditionStatus.Ready,
      )
      if (viewer && !ready) return json(404, RENDITION_NOT_FOUND)
      // Members get a real stream for the private-video player page; other
      // pages leave it pending so the player stays loading, with controls.
      const file = streamFile(url)
      if (file && servePlayableStream) {
        return route.fulfill({
          status: 200,
          headers: { ...headers, 'content-type': file.type },
          body: file.body,
        })
      }
      return
    }
    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') return json(200, ACCOUNT.prefs)
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '1.8.0' })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, { roles: OWNER_ROLES, scopes: OWNER_SCOPES })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === `/projects/${PROJECT_ID}` ||
      apiPath === `/organization/projects/${PROJECT_ID}` ||
      apiPath === `/projects/${PROJECT_ID}/console-access` ||
      apiPath === '/project'
    )
      return json(200, PROJECT)
    if (apiPath === '/storage/buckets') {
      calls.bucketLists.push(url)
      return json(200, { total: 0, buckets: [] })
    }
    if (
      apiPath ===
      `/storage/buckets/${video.bucketId}/files/${video.fileId}/view`
    ) {
      calls.sourceViews.push(url)
      return route.fulfill({ status: 200, headers, body: '' })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return calls
}

/** These specs run on the self-hosted profile. */
async function selectSelfHostedProfile(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'self-hosted', features: {} }),
    )
  })
}

async function open(page: Page, path: string, ready: (page: Page) => Locator) {
  await page.goto(`/projects/${PROJECT_ID}/videos${path}`, {
    waitUntil: 'domcontentloaded',
  })
  await expect(ready(page)).toBeVisible({ timeout: 60_000 })
}

/** Full-page screenshot once the console's loading overlay is gone. */
async function screenshot(page: Page, name: string) {
  await expect(page.locator('[data-fullscreen-loader]')).toBeHidden()
  await page.screenshot({
    path: test.info().outputPath(name),
    fullPage: true,
  })
}

/** A duration as the inspector writes it, `412 ms` or `1.52 s`, in ms. */
function duration(text: string | null | undefined): number {
  const value = text?.trim() ?? ''
  if (value.endsWith(' ms')) return Number(value.slice(0, -3))
  if (value.endsWith(' s')) return Number(value.slice(0, -2)) * 1000
  throw new Error(`Not a duration: "${value}"`)
}

const profileRow = (page: Page, name: string) =>
  page.getByRole('row', { name: new RegExp(`Select profile ${name}`) })

test.describe('videos (mocked API)', () => {
  test('lists the profiles of every enabled codec', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page)
    await open(page, '/profiles', (page) => profileRow(page, '720p'))

    await expect(profileRow(page, 'Archive VP9')).toBeVisible()
    await expect(
      profileRow(page, 'Archive VP9').getByRole('cell', {
        name: 'vp9',
        exact: true,
      }),
    ).toBeVisible()
    await expect(
      profileRow(page, '720p').getByRole('cell', { name: 'h264', exact: true }),
    ).toBeVisible()
    // Every enabled codec is filtered through queries, not the removed `codec` param.
    await expect
      .poll(() =>
        calls.profileLists.map((url) => ({
          codec: url.searchParams.get('codec'),
          codecs: codecFilter(url),
        })),
      )
      .toContainEqual({ codec: null, codecs: ['h264', 'vp9'] })

    await screenshot(page, 'videos-profiles.png')
  })

  test('creates a profile with the chosen codec', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page)
    await open(page, '/profiles', (page) => profileRow(page, '720p'))

    await page.getByRole('button', { name: 'Create profile' }).first().click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.getByText('Codec', { exact: true })).toBeVisible()
    await dialog.getByRole('radio', { name: /VP9/ }).click()
    await page.screenshot({
      path: test.info().outputPath('videos-profile-codec.png'),
    })
    await dialog.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => calls.profileCreates.length).toBe(1)
    expect(calls.profileCreates[0].postDataJSON()).toMatchObject({
      codec: 'vp9',
    })
    // The saved profile is listed under its codec once the dialog closes.
    await expect(dialog).toBeHidden()
    const created = String(calls.profileCreates[0].postDataJSON().name)
    await expect(
      page
        .getByRole('row', { name: new RegExp(`Select profile ${created}`) })
        .filter({ has: page.getByRole('cell', { name: 'vp9', exact: true }) }),
    ).toBeVisible()
  })

  test('creates several preset profiles at once', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page)
    await open(page, '/profiles', (page) => profileRow(page, '720p'))

    await page.getByRole('button', { name: 'Create profile' }).first().click()
    const dialog = page.getByRole('dialog')
    // 720p is selected by default; add two more.
    await expect(dialog.getByRole('checkbox', { name: /720p/ })).toBeChecked()
    await dialog.getByRole('checkbox', { name: /360p/ }).click()
    await dialog
      .getByRole('checkbox', { name: new RegExp(REJECTED_PRESET) })
      .click()
    await page.screenshot({
      path: test.info().outputPath('videos-profile-presets.png'),
    })
    await dialog
      .getByRole('button', { name: 'Create (3)', exact: true })
      .click()

    await expect.poll(() => calls.profileCreates.length).toBe(3)
    expect(
      calls.profileCreates.map((request) => request.postDataJSON().name).sort(),
    ).toEqual(['1440p', '360p', '720p'])
    // The rejected preset stays selected so it can be retried.
    await expect(page.getByText('2 profiles created')).toBeVisible()
    await expect(dialog).toBeVisible()
    await expect(
      dialog.getByRole('checkbox', { name: new RegExp(REJECTED_PRESET) }),
    ).toBeChecked()
    await expect(
      dialog.getByRole('checkbox', { name: /360p/ }),
    ).not.toBeChecked()
  })

  // Hebrew is the right-to-left language.
  for (const { width, language, title } of [
    { width: 1920, language: 'en', title: 'Stream video with Appwrite' },
    { width: 1280, language: 'en', title: 'Stream video with Appwrite' },
    { width: 1024, language: 'en', title: 'Stream video with Appwrite' },
    { width: 1280, language: 'he', title: 'סטרימינג של וידאו עם Appwrite' },
  ] as const) {
    test(`fits the empty state in a ${width}px window in ${language} without a horizontal scroll`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 900 })
      await page.addInitScript((language) => {
        window.localStorage.setItem('debug:language', language)
      }, language)
      await selectSelfHostedProfile(page)
      await mockAppwriteApi(page)
      // No videos yet: the list shows the empty state.
      await page.route(/\/v1\/videos(\?.*)?$/, (route) =>
        route.request().method() === 'GET'
          ? route.fulfill({
              status: 200,
              headers: {
                ...corsHeaders(route),
                'content-type': 'application/json',
              },
              body: JSON.stringify({ total: 0, videos: [] }),
            })
          : route.fallback(),
      )
      const heading = page.getByRole('heading', { name: title })
      await open(page, '', () => heading)

      // How far the page, or any scroll container around the empty state,
      // scrolls sideways.
      const overflow = await heading.evaluate((element) => {
        let widest = 0
        for (
          let node = element.parentElement;
          node;
          node = node.parentElement
        ) {
          const scrolls =
            node === document.documentElement ||
            ['auto', 'scroll'].includes(getComputedStyle(node).overflowX)
          if (scrolls) {
            widest = Math.max(widest, node.scrollWidth - node.clientWidth)
          }
        }
        return widest
      })
      expect(overflow).toBe(0)
      await screenshot(page, `videos-empty-${width}-${language}.png`)
    })
  }

  test('locks the player until a rendition is ready', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page, VIDEO, [
      {
        ...RENDITIONS[0],
        status: VideoRenditionStatus.Started,
        progress: 40,
        endedAt: '',
      },
    ])
    await open(page, `/${VIDEO_ID}`, (page) =>
      page.locator('[data-player-state="locked"]'),
    )

    await expect(
      page.getByText(
        'Renditions are still encoding. Playback starts when one is ready.',
      ),
    ).toBeVisible()
    await expect(page.getByRole('button', { name: /^Play/ })).toHaveCount(0)
    expect(calls.sourceViews).toHaveLength(0)

    await screenshot(page, 'videos-player-locked.png')
  })

  test('keeps the overview player size for a letterboxed video', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    // A 2.39:1 source in 16:9 renditions decodes as a padded 16:9 frame.
    await mockAppwriteApi(
      page,
      { ...VIDEO, width: 1920, height: 804, aspectRatio: '2.39:1' },
      RENDITIONS,
      PROFILES,
      true,
    )
    await open(page, `/${VIDEO_ID}/settings`, (page) =>
      page.getByRole('switch', { name: 'Public playback' }),
    )
    await page.evaluate(() => {
      const heights: number[] = []
      ;(window as unknown as { heights: number[] }).heights = heights
      const sample = () => {
        const frame = document.querySelector('video')?.parentElement
        if (frame)
          heights.push(Math.round(frame.getBoundingClientRect().height))
        requestAnimationFrame(sample)
      }
      sample()
    })

    await page
      .locator(`a[href$="/videos/${VIDEO_ID}"][data-status]`)
      .first()
      .click()
    const video = page.locator('video')
    await expect
      .poll(() => video.evaluate((node: HTMLVideoElement) => node.videoHeight))
      .toBeGreaterThan(0)
    await page.waitForTimeout(500)

    const heights = await page.evaluate(
      () => (window as unknown as { heights: number[] }).heights,
    )
    expect(heights.length).toBeGreaterThan(0)
    expect(new Set(heights).size).toBe(1)
  })

  test('keeps the player size when the stream loads', async ({ page }) => {
    await selectSelfHostedProfile(page)
    // Rendition sizes round, so the 16:9 stream is a hair off the source
    // ratio. The frame keeps the source ratio it rendered with first.
    await mockAppwriteApi(
      page,
      { ...VIDEO, width: 1000, height: 560 },
      RENDITIONS,
      PROFILES,
      true,
    )
    await open(page, `/${VIDEO_ID}`, (page) => page.locator('video'))
    const video = page.locator('video')
    await expect
      .poll(() => video.evaluate((node: HTMLVideoElement) => node.readyState))
      .toBeGreaterThanOrEqual(1)

    const frame = (await video.boundingBox())!
    expect(Math.abs(frame.height - (frame.width * 560) / 1000)).toBeLessThan(1)
  })

  test('shows encoding progress on every video tab', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, VIDEO, [
      {
        ...RENDITIONS[0],
        status: VideoRenditionStatus.Started,
        progress: 40,
        endedAt: '',
      },
      {
        ...RENDITIONS[0],
        $id: 'rendition000000000000002',
        name: '1080p',
        width: 1920,
        height: 1080,
      },
    ])
    const progress = page.getByText('Processing renditions')
    const link = page.getByRole('link', { name: 'View renditions' })

    await open(page, `/${VIDEO_ID}`, () => progress)
    await expect(link).toBeVisible()
    await screenshot(page, 'videos-progress-overview.png')

    await open(page, `/${VIDEO_ID}/timeline`, () => progress)
    await expect(link).toBeVisible()

    await open(page, `/${VIDEO_ID}/renditions`, () => progress)
    await expect(link).toHaveCount(0)
  })

  test('shows rendition status right after the ID', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    const headers = page.getByRole('columnheader')

    await open(page, `/${VIDEO_ID}/renditions`, () =>
      headers.filter({ hasText: 'Status' }),
    )

    const names = (await headers.allInnerTexts()).map((text) => text.trim())
    const id = names.indexOf('ID')
    expect(id).toBeGreaterThanOrEqual(0)
    expect(names[id + 1]).toBe('Status')
  })

  test('docks a small player while scrolling the overview', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    await page.setViewportSize({ width: 1280, height: 720 })
    await mockAppwriteApi(page)
    await open(page, `/${VIDEO_ID}`, (page) => page.locator('video'))
    const player = page.locator('[data-player-docked]')
    await expect(player).toHaveCount(0)

    const video = page.locator('video')
    const fullHeight = (await video.boundingBox())!.height
    // Scroll the page area that holds the player.
    const scrollBy = (dy: number) =>
      video.evaluate((node, dy) => {
        let el = node.parentElement
        while (
          el &&
          !['auto', 'scroll'].includes(getComputedStyle(el).overflowY)
        )
          el = el.parentElement
        el?.scrollBy(0, dy)
      }, dy)

    // The inspector below loads after the player; scroll once there is room.
    await expect
      .poll(async () => {
        await scrollBy(600)
        return player.count()
      })
      .toBe(1)
    await expect
      .poll(async () => (await video.boundingBox())!.height)
      .toBeLessThan(fullHeight / 2)
    // Stays pinned to the top of the scroll area. Measure once the docking
    // slide-in has finished, or the 4px slide reads as the player moving.
    await player.evaluate((node) =>
      Promise.all(node.getAnimations().map((animation) => animation.finished)),
    )
    const docked = (await player.boundingBox())!
    await scrollBy(300)
    await expect
      .poll(async () => (await player.boundingBox())!.y)
      .toBeCloseTo(docked.y, 0)
    // The controls sit beside the picture, not over it.
    const play = player.getByRole('button', { name: 'Play', exact: true })
    await expect(play).toBeVisible()
    expect((await play.boundingBox())!.x).toBeGreaterThan(
      (await video.boundingBox())!.x,
    )
    await screenshot(page, 'videos-player-docked.png')

    await scrollBy(-5000)
    await expect(player).toHaveCount(0)
  })

  test('times the first frame from the loaded manifest', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, VIDEO, RENDITIONS, PROFILES, true)
    // A slow manifest is not counted; a slow first segment is.
    const delays: Record<string, number> = {
      'master.m3u8': 1500,
      'segment0.m4s': 400,
    }
    await page.route(`**/v1/videos/${VIDEO_ID}/outputs/**`, async (route) => {
      const name = new URL(route.request().url()).pathname.split('/').pop()
      await new Promise((resolve) => setTimeout(resolve, delays[name!] ?? 0))
      await route.fallback()
    })
    await open(page, `/${VIDEO_ID}`, (page) =>
      page.getByText('Time to first frame', { exact: true }),
    )

    const tile = page
      .locator('dl > div')
      .filter({ hasText: 'Time to first frame' })
    await expect(tile.locator('dd')).toHaveText(/\d/, { timeout: 30_000 })
    const startupMs = duration(await tile.locator('dd').textContent())
    expect(startupMs).toBeGreaterThanOrEqual(400)
    expect(startupMs).toBeLessThan(1500)
    const hint = (await tile.locator('p').textContent()) ?? ''
    expect(hint.startsWith('Manifest (not counted): ')).toBe(true)
    // The hint is in 10 ms steps and timed by the player, not by the route's delay.
    expect(duration(hint.split(': ')[1])).toBeGreaterThanOrEqual(
      delays['master.m3u8'] - 100,
    )
    await tile.screenshot({
      path: test.info().outputPath('videos-inspector-first-frame.png'),
    })
  })

  for (const status of [404, 401] as const) {
    test(`lets a project member watch a private video on the player page (${status})`, async ({
      page,
    }) => {
      await selectSelfHostedProfile(page)
      const calls = await mockAppwriteApi(
        page,
        VIDEO,
        RENDITIONS,
        PROFILES,
        true,
        status,
      )
      await page.goto(`/player/${VIDEO_ID}?project=${PROJECT_ID}`, {
        waitUntil: 'domcontentloaded',
      })

      await expect(
        page.getByText(
          'Visitors get an error here. You can watch because you are a project member.',
        ),
      ).toBeVisible({ timeout: 60_000 })
      expect(
        calls.manifests.some((url) => url.searchParams.get('mode') !== 'admin'),
      ).toBe(true)
      expect(
        calls.manifests.some((url) => url.searchParams.get('mode') === 'admin'),
      ).toBe(true)
      await expect(page.getByText(/manifestLoadError/)).toHaveCount(0)
      // The Console stream actually plays.
      await expect
        .poll(() =>
          page
            .locator('video')
            .evaluate((video: HTMLVideoElement) => video.readyState),
        )
        .toBeGreaterThanOrEqual(2)
      await page.screenshot({
        path: test.info().outputPath('videos-player-private.png'),
      })
    })
  }

  /**
   * A private video only the app user `APP_JWT` names can read. Records every
   * video request; registered after `mockAppwriteApi`, so it answers first.
   */
  const APP_JWT = 'app.user.jwt'
  async function serveToAppUser(page: Page) {
    const requests: { path: string; jwt?: string; mode: string | null }[] = []
    await page.route(`**/v1/videos/${VIDEO_ID}**`, async (route) => {
      const request = route.request()
      if (request.method() === 'OPTIONS') return route.fallback()
      const url = new URL(request.url())
      const headers = await request.allHeaders()
      requests.push({
        path: url.pathname,
        jwt: headers['x-appwrite-jwt'],
        mode:
          url.searchParams.get('mode') ?? headers['x-appwrite-mode'] ?? null,
      })
      if (headers['x-appwrite-jwt'] !== APP_JWT) {
        return route.fulfill({
          status: 404,
          headers: {
            ...corsHeaders(route),
            'content-type': 'application/json',
          },
          body: JSON.stringify({
            message: 'Video with the requested ID could not be found.',
            code: 404,
            type: 'video_not_found',
            version: '1.0',
          }),
        })
      }
      const file = STREAM[url.pathname.split('/').pop() ?? '']
      if (file) {
        return route.fulfill({
          status: 200,
          headers: { ...corsHeaders(route), 'content-type': file.type },
          body: file.body,
        })
      }
      return route.fallback()
    })
    return requests
  }

  test('plays a private video as the app user its JWT names', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, VIDEO, RENDITIONS, PROFILES)
    const requests = await serveToAppUser(page)
    await page.goto(
      `/player/${VIDEO_ID}?project=${PROJECT_ID}&jwt=${APP_JWT}`,
      { waitUntil: 'domcontentloaded' },
    )

    await expect
      .poll(
        () =>
          page
            .locator('video')
            .evaluate((video: HTMLVideoElement) => video.readyState),
        { timeout: 60_000 },
      )
      .toBeGreaterThanOrEqual(2)
    // The video, its renditions, the playlist and its segments all went as
    // the app user, and none in the Console's admin mode.
    const paths = requests.map((request) => request.path)
    expect(paths).toContain(`/v1/videos/${VIDEO_ID}`)
    expect(paths).toContain(`/v1/videos/${VIDEO_ID}/renditions`)
    expect(paths.some((path) => path.endsWith('.m4s'))).toBe(true)
    expect(requests.filter((request) => request.jwt !== APP_JWT)).toEqual([])
    expect(requests.filter((request) => request.mode !== null)).toEqual([])
    await expect(page.getByText('This video is private')).toHaveCount(0)
  })

  test('shows a private video as private when its JWT is refused', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, VIDEO, RENDITIONS, PROFILES, true)
    const requests = await serveToAppUser(page)
    await page.goto(
      `/player/${VIDEO_ID}?project=${PROJECT_ID}&jwt=expired.app.jwt`,
      { waitUntil: 'domcontentloaded' },
    )

    await expect(page.getByText('This video is private')).toBeVisible({
      timeout: 60_000,
    })
    // Refused as the app user, then as a visitor; never through the Console,
    // so no Sign in and no member preview.
    expect(requests.length).toBeGreaterThan(0)
    expect(requests.filter((request) => request.mode !== null)).toEqual([])
    await expect(page.getByRole('link', { name: 'Sign in' })).toHaveCount(0)
    await expect(page.locator('video')).toHaveCount(0)
  })

  test('plays the player page with the options in its query string', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, VIDEO, RENDITIONS, PROFILES, true)
    await page.goto(
      `/player/${VIDEO_ID}?project=${PROJECT_ID}&muted=1&loop=1&controls=0`,
      { waitUntil: 'domcontentloaded' },
    )

    const video = page.locator('video')
    await expect
      .poll(
        () => video.evaluate((element: HTMLVideoElement) => element.readyState),
        { timeout: 60_000 },
      )
      .toBeGreaterThanOrEqual(2)
    expect(
      await video.evaluate((element: HTMLVideoElement) => ({
        muted: element.muted,
        loop: element.loop,
      })),
    ).toEqual({ muted: true, loop: true })
    // `controls=0` leaves no control bar.
    await expect(page.getByRole('slider', { name: 'Seek' })).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Settings' })).toHaveCount(0)
  })

  test('edits the player through its query string from Preview', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    // The page header's Preview, after the one under the sidebar thumbnail.
    const preview = page
      .getByRole('button', { name: 'Preview', exact: true })
      .last()
    await open(page, `/${VIDEO_ID}`, () => preview)

    await preview.click()
    const panel = page.getByRole('dialog').filter({ hasText: 'Player preview' })
    await expect(panel).toBeVisible()
    const frame = panel.locator('iframe')
    const query = panel.getByLabel('Query string')
    // The mocked project is on a regional host, so the link carries its region.
    const base = `?project=${PROJECT_ID}&region=default`
    await expect(query).toHaveValue(base)

    // An option writes its parameter...
    await panel.getByRole('switch', { name: 'Loop' }).click()
    await expect(query).toHaveValue(`${base}&loop=1`)
    await expect
      .poll(() => frame.getAttribute('src'))
      .toContain(`/player/${VIDEO_ID}${base}&loop=1`)

    // ...and a typed parameter sets the option. Leaving the field rebuilds the
    // string, which puts the region back ahead of the options.
    await query.fill(`?project=${PROJECT_ID}&loop=1&start=5&controls=0`)
    await query.press('Enter')
    await expect(
      panel.getByRole('switch', { name: 'Player controls' }),
    ).not.toBeChecked()
    await expect(panel.getByText('0:05', { exact: true })).toBeVisible()
    await expect(query).toHaveValue(`${base}&start=5&loop=1&controls=0`)
    await expect
      .poll(() => frame.getAttribute('src'))
      .toContain('start=5&loop=1&controls=0')
    await screenshot(page, 'videos-player-preview.png')
  })

  for (const viewport of [
    { width: 1280, height: 720 },
    { width: 1024, height: 600 },
  ]) {
    test(`fits the Preview panel in a ${viewport.width}×${viewport.height} window`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport)
      await selectSelfHostedProfile(page)
      await mockAppwriteApi(page)
      // The Preview under the sidebar thumbnail, which sits lowest.
      const preview = page
        .getByRole('button', { name: 'Preview', exact: true })
        .first()
      await open(page, `/${VIDEO_ID}`, () => preview)

      await preview.click()
      const panel = page
        .getByRole('dialog')
        .filter({ hasText: 'Player preview' })
      await expect(panel).toBeVisible()
      const box = await panel.boundingBox()
      expect(box!.y + box!.height).toBeLessThanOrEqual(viewport.height)
      // The player, the query string and the actions all fit without a scroll.
      await expect(panel.locator('iframe')).toBeInViewport({ ratio: 1 })
      await expect(panel.getByLabel('Query string')).toBeInViewport({
        ratio: 1,
      })
      await expect(
        panel.getByRole('button', { name: 'Copy URL' }),
      ).toBeInViewport({ ratio: 1 })
      await screenshot(
        page,
        `videos-player-preview-${viewport.width}x${viewport.height}.png`,
      )
    })
  }

  test('warns that a video is private', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    const warning = page.getByText('This video is private', { exact: true })

    await open(page, `/${VIDEO_ID}`, () => warning)
    await expect(
      page.getByText('Only project members and API keys can watch it.', {
        exact: false,
      }),
    ).toBeVisible()
    await expect(page.getByRole('button', { name: 'Make public' })).toHaveCount(
      0,
    )
    await screenshot(page, 'videos-private-warning.png')
  })

  test('opens the video permissions from the private warning', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page, {
      ...VIDEO,
      $permissions: ['read("users")', 'update("users")'],
    })
    const warning = page.getByText('This video is private', { exact: true })

    await open(page, `/${VIDEO_ID}`, () => warning)
    await expect(
      page.getByText(
        'Only signed-in users with read access can watch it in your app.',
        { exact: false },
      ),
    ).toBeVisible()
    await page.getByRole('link', { name: 'Permissions' }).click()

    const toggle = page.getByRole('switch', { name: 'Public playback' })
    await expect(toggle).not.toBeChecked()
    await screenshot(page, 'videos-settings-access.png')
    await toggle.click()

    await expect(toggle).toBeChecked()
    await expect(warning).toHaveCount(0)
    // A sparse PATCH: the name is not resent.
    expect(calls.videoUpdates).toEqual([
      {
        permissions: ['read("users")', 'update("users")', 'read("any")'],
      },
    ])
  })

  test('shows no private warning for a public video', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, { ...VIDEO, $permissions: ['read("any")'] })

    await open(page, `/${VIDEO_ID}/settings`, (page) =>
      page.getByRole('switch', { name: 'Public playback' }),
    )

    await expect(
      page.getByRole('switch', { name: 'Public playback' }),
    ).toBeChecked()
    await expect(page.getByText('This video is private')).toHaveCount(0)
  })

  test('asks for a rendition when a video has none', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page, VIDEO, [])
    await open(page, `/${VIDEO_ID}`, (page) =>
      page.getByText('Create a rendition to play this video.'),
    )

    await expect(page.locator('[data-player-state="locked"]')).toBeVisible()
    expect(calls.sourceViews).toHaveLength(0)
  })

  test('reloads buckets each time the create wizard opens', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page)
    await open(page, '', (page) =>
      page.getByRole('button', { name: 'Create video' }).first(),
    )

    const createVideo = page
      .getByRole('button', { name: 'Create video' })
      .first()
    await createVideo.click()
    await expect(page.getByText('Destination bucket').first()).toBeVisible()
    await expect.poll(() => calls.bucketLists.length).toBeGreaterThan(0)
    const afterFirstOpen = calls.bucketLists.length

    await page.keyboard.press('Escape')
    await expect(page.getByText('Destination bucket')).toHaveCount(0)
    await createVideo.click()
    await expect(page.getByText('Destination bucket').first()).toBeVisible()
    await expect
      .poll(() => calls.bucketLists.length)
      .toBeGreaterThan(afterFirstOpen)
  })

  test('creates profiles from the wizard when there are none', async ({
    page,
  }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page, VIDEO, RENDITIONS, [])
    await open(page, '', (page) =>
      page.getByRole('button', { name: 'Create video' }).first(),
    )
    await page.getByRole('button', { name: 'Create video' }).first().click()

    await page.getByRole('button', { name: 'Create profiles' }).click()
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('checkbox', { name: /360p/ }).click()
    await dialog
      .getByRole('button', { name: 'Create (2)', exact: true })
      .click()

    await expect.poll(() => calls.profileCreates.length).toBe(2)
    await expect(dialog).toBeHidden()
    // The new profiles show up in the wizard, selected.
    await expect(
      page.getByRole('checkbox', { name: 'Select all' }),
    ).toBeChecked()
    await expect(
      page.getByText('No profiles yet.', { exact: false }),
    ).toHaveCount(0)
    await screenshot(page, 'videos-wizard-profiles.png')
  })

  test('shows the timeline from its thumbnail sheets', async ({ page }) => {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(page)
    await open(page, `/${VIDEO_ID}/timeline`, (page) =>
      page.getByText('Timeline file', { exact: true }),
    )

    await expect(page.getByText('Sprite sheets')).toBeVisible()
    await expect.poll(() => calls.thumbnails.length).toBeGreaterThan(0)
    expect(calls.thumbnails[0].searchParams.get('project')).toBe(PROJECT_ID)
    await expect(page.getByText('Set as preview')).toHaveCount(0)

    // Each thumbnail shows its own frame of the sheet: red, then blue.
    const frames = page.locator(
      '[data-cue-index] [style*="background-position"]',
    )
    await expect(frames).toHaveCount(2)
    const colors = await frames.evaluateAll(async (nodes) => {
      const style = getComputedStyle(nodes[0])
      const src = style.backgroundImage.slice(5, -2)
      const image = new Image()
      image.crossOrigin = 'anonymous'
      image.src = src
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.naturalWidth
      canvas.height = image.naturalHeight
      const context = canvas.getContext('2d')!
      context.drawImage(image, 0, 0)
      return nodes.map((node) => {
        const box = getComputedStyle(node)
        const [x, y] = box.backgroundPosition
          .split(' ')
          .map((value) => -parseFloat(value))
        const [r, , b] = context.getImageData(
          x + parseFloat(box.width) / 2,
          y + parseFloat(box.height) / 2,
          1,
          1,
        ).data
        return r > b ? 'red' : 'blue'
      })
    })
    expect(colors).toEqual(['red', 'blue'])

    await screenshot(page, 'videos-timeline.png')
  })

  test('downloads the timeline file and thumbnails', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    await open(page, `/${VIDEO_ID}/timeline`, (page) =>
      page.getByText('Timeline file', { exact: true }),
    )
    const download = (card: string) =>
      page
        .locator('section')
        .filter({ has: page.getByRole('heading', { name: card }) })
        .getByRole('button', { name: 'Download' })

    const [vtt] = await Promise.all([
      page.waitForEvent('download'),
      download('Timeline file').click(),
    ])
    expect(vtt.suggestedFilename()).toBe('launch-keynote-timeline.vtt')
    expect(readFileSync(await vtt.path(), 'utf8')).toBe(TIMELINE)

    const [archive] = await Promise.all([
      page.waitForEvent('download'),
      download('Thumbnails').click(),
    ])
    expect(archive.suggestedFilename()).toBe('launch-keynote-thumbnails.tar.gz')
    const tar = gunzipSync(readFileSync(await archive.path()))
    const listing = tar.toString('latin1')
    expect(listing).toContain('timeline.vtt')
    expect(listing).toContain('sprite-1.png#xywh=160,0,160,90')
    // The sheet is stored byte for byte.
    expect(tar.includes(THUMBNAIL)).toBe(true)
  })

  test('skips a black opening frame for the poster', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    // Later routes win: the first sheet frame is black, the second detailed.
    await page.route(`**/v1/videos/${VIDEO_ID}/thumbnails/**`, (route) =>
      route.fulfill({
        status: 200,
        headers: { ...corsHeaders(route), 'content-type': 'image/png' },
        body: fixture('sprite-poster.png'),
      }),
    )
    await open(page, `/${VIDEO_ID}/settings`, (page) =>
      page.locator('aside [style*="background-position"]').first(),
    )

    await expect(
      page.locator('aside [style*="background-position"]').first(),
    ).toHaveCSS('background-position', '-160px 0px')
  })

  test('letterboxes list thumbnails in black', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    const frame = page
      .locator(
        `main a[href$="/videos/${VIDEO_ID}"] [style*="background-position"]`,
      )
      .first()

    await open(page, '', () => frame)

    await expect(frame.locator('..')).toHaveCSS(
      'background-color',
      'rgb(0, 0, 0)',
    )
  })

  test('reports a timeline that failed', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, {
      ...VIDEO,
      timelineStatus: VideoTimelineStatus.Error,
      timelineError: 'ffmpeg exited with code 1',
    })
    await open(page, `/${VIDEO_ID}/timeline`, (page) =>
      page.getByText('Timeline generation failed', { exact: true }),
    )

    await expect(page.getByText('ffmpeg exited with code 1')).toBeVisible()

    await screenshot(page, 'videos-timeline-error.png')
  })

  test('shows an audio-only video has no timeline', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page, {
      ...VIDEO,
      width: 0,
      height: 0,
      videoCodec: '',
      timelineStatus: VideoTimelineStatus.Skipped,
    })
    await open(page, `/${VIDEO_ID}/timeline`, (page) =>
      page.getByText('No timeline for this video', { exact: true }),
    )
  })

  test('shows why a caption failed', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(page)
    await open(page, `/${VIDEO_ID}/captions`, (page) =>
      page.getByRole('link', { name: 'Hebrew', exact: true }),
    )

    const failed = page.getByText('Failed', { exact: true })
    await expect(failed).toBeVisible()
    await failed.hover()
    await expect(page.getByRole('tooltip')).toContainText(CAPTION_ERROR)

    await page.screenshot({
      path: test.info().outputPath('videos-captions.png'),
    })
  })

  /**
   * The player page for each viewer of a private and of a public video, once
   * for the HLS player and once for the DASH one. `mockAppwriteApi` answers by
   * who is behind the page (see `Viewer`) and records every stream request,
   * so a test reads off whether the stream went out as a visitor's or in
   * admin mode.
   */
  const MEMBER_BANNER =
    'Visitors get an error here. You can watch because you are a project member.'
  const PRIVATE_SCREEN = 'Its owner has not made it public.'
  const NOT_FOUND_SCREEN =
    'This video does not exist or was removed. Check the link and try again.'
  const PUBLIC_VIDEO: Models.Video = {
    ...VIDEO,
    $permissions: ['read("any")'],
  }
  const PLAYER_PATH = `/player/${VIDEO_ID}?project=${PROJECT_ID}`
  /**
   * Another site, holding the player page in a frame as an embed code does.
   * It is a real page on the loopback address, under its own origin: Chrome
   * refuses a frame of a local page inside one it cannot place on the local
   * network, which is what a mocked response looks like. It is taller than the
   * window, so it scrolls.
   */
  const embeddingSites: Server[] = []
  async function serveEmbeddingSite(src: string): Promise<string> {
    const site = createServer((_request, response) => {
      response.writeHead(200, { 'content-type': 'text/html' })
      response.end(`<!doctype html>
<title>Another site</title>
<iframe
  src="${src}"
  title="Launch keynote"
  allow="autoplay; fullscreen; picture-in-picture"
  allowfullscreen
  style="width:100%;aspect-ratio:16/9;border:0;"
></iframe>
<div style="height:200vh"></div>`)
    })
    embeddingSites.push(site)
    await new Promise<void>((resolve) => site.listen(0, '127.0.0.1', resolve))
    return `http://127.0.0.1:${(site.address() as AddressInfo).port}/`
  }
  test.afterEach(async () => {
    for (const site of embeddingSites.splice(0)) {
      await new Promise((resolve) => site.close(resolve))
    }
  })

  const readyState = (video: Locator) =>
    video.evaluate((element: HTMLVideoElement) => element.readyState)

  async function expectPlaying(player: Locator) {
    await expect
      .poll(() => readyState(player.locator('video')), { timeout: 60_000 })
      .toBeGreaterThanOrEqual(2)
  }

  const adminRequests = (calls: Calls) =>
    calls.manifests.filter((url) => url.searchParams.get('mode') === 'admin')

  for (const output of [VideoOutput.Hls, VideoOutput.Dash]) {
    const renditions = [{ ...RENDITIONS[0], output }]

    /**
     * Opens the player page as `viewer`: on the Console's own site, or in a
     * frame on another site. Resolves to the page's body, wherever it is.
     */
    async function openPlayer(
      page: Page,
      video: Models.Video,
      viewer: Viewer,
      where: 'console' | 'embedded' = 'console',
    ) {
      await selectSelfHostedProfile(page)
      const calls = await mockAppwriteApi(
        page,
        video,
        renditions,
        PROFILES,
        true,
        404,
        viewer,
      )
      if (where === 'console') {
        await page.goto(PLAYER_PATH, { waitUntil: 'domcontentloaded' })
        return { calls, player: page.locator('body') }
      }
      const src = new URL(PLAYER_PATH, String(test.info().project.use.baseURL))
      const site = await serveEmbeddingSite(src.href)
      // Past the mock, which answers every page it does not know.
      await page.route(`${site}**`, (route) => route.continue())
      await page.goto(site, { waitUntil: 'domcontentloaded' })
      return { calls, player: page.frameLocator('iframe').locator('body') }
    }

    test(`plays a private video for a project member (${output})`, async ({
      page,
    }) => {
      const { calls, player } = await openPlayer(page, VIDEO, 'member')

      await expect(player.getByText(MEMBER_BANNER)).toBeVisible({
        timeout: 60_000,
      })
      await expectPlaying(player)
      // Refused as a visitor first, then streamed in admin mode.
      expect(adminRequests(calls).length).toBeGreaterThan(0)
      expect(adminRequests(calls).length).toBeLessThan(calls.manifests.length)
    })

    test(`plays a private video in the Console's Player preview (${output})`, async ({
      page,
    }) => {
      await selectSelfHostedProfile(page)
      await mockAppwriteApi(
        page,
        VIDEO,
        renditions,
        PROFILES,
        true,
        404,
        'member',
      )
      // The page header's Preview, after the one under the sidebar thumbnail.
      const preview = page
        .getByRole('button', { name: 'Preview', exact: true })
        .last()
      await open(page, `/${VIDEO_ID}`, () => preview)
      await preview.click()

      // The player page in the dialog's frame, next to the Console's own player.
      const player = page
        .getByRole('dialog')
        .filter({ hasText: 'Player preview' })
        .frameLocator('iframe')
        .locator('body')
      await expect(player.getByText(MEMBER_BANNER)).toBeVisible({
        timeout: 60_000,
      })
      await expectPlaying(player)
    })

    test(`tells a guest that a private video was not found (${output})`, async ({
      page,
    }) => {
      const { calls, player } = await openPlayer(page, VIDEO, 'guest')

      // The API answers a guest the same for a private video and a missing one.
      await expect(player.getByText(NOT_FOUND_SCREEN)).toBeVisible({
        timeout: 60_000,
      })
      await expect(player.getByText(MEMBER_BANNER)).toHaveCount(0)
      await expect(player.locator('video')).toHaveCount(0)
      expect(calls.manifests).toEqual([])
    })

    test(`shows another account a private video as private (${output})`, async ({
      page,
    }) => {
      const { calls, player } = await openPlayer(page, VIDEO, 'other')

      await expect(player.getByText(PRIVATE_SCREEN)).toBeVisible({
        timeout: 60_000,
      })
      await expect(player.getByText(MEMBER_BANNER)).toHaveCount(0)
      await expect(player.locator('video')).toHaveCount(0)
      // Never streamed through the Console session.
      expect(adminRequests(calls)).toEqual([])
    })

    const publicViewers = [
      ['a project member', 'member', 'console'],
      ['a project member', 'member', 'embedded'],
      ['another account', 'other', 'console'],
      ['another account', 'other', 'embedded'],
      ['a guest', 'guest', 'embedded'],
    ] as const

    for (const [who, viewer, where] of publicViewers) {
      const place =
        where === 'console' ? 'on the Console' : 'embedded in another site'

      test(`plays a public video for ${who}, ${place} (${output})`, async ({
        page,
      }) => {
        const { calls, player } = await openPlayer(
          page,
          PUBLIC_VIDEO,
          viewer,
          where,
        )

        await expectPlaying(player)
        await expect(player.getByText(MEMBER_BANNER)).toHaveCount(0)
        await expect(player.getByText(PRIVATE_SCREEN)).toHaveCount(0)
        // A public stream goes out as a visitor's, never with the Console session.
        expect(calls.manifests.length).toBeGreaterThan(0)
        expect(adminRequests(calls)).toEqual([])
      })
    }

    test(`scrolls the site around an embedded player (${output})`, async ({
      page,
    }) => {
      const { player } = await openPlayer(
        page,
        PUBLIC_VIDEO,
        'guest',
        'embedded',
      )
      await expectPlaying(player)
      const scrollY = () => page.evaluate(() => window.scrollY)

      // The player has nothing to scroll, so the wheel moves the page.
      await page.locator('iframe').hover()
      await page.mouse.wheel(0, 150)
      await expect.poll(scrollY).toBe(150)
      await page.mouse.wheel(0, -150)
      await expect.poll(scrollY).toBe(0)
    })
  }

  // Shaka lets go of the `<video>` asynchronously. A stream loaded into it
  // before that finished lost its source and stayed loading, with no error.
  test('reloads a DASH stream', async ({ page }) => {
    await selectSelfHostedProfile(page)
    await mockAppwriteApi(
      page,
      VIDEO,
      [{ ...RENDITIONS[0], output: VideoOutput.Dash }],
      PROFILES,
      true,
    )
    await open(page, `/${VIDEO_ID}`, (page) =>
      page.getByRole('button', { name: 'Settings', exact: true }),
    )
    const video = page.locator('video')
    const source = () =>
      video.evaluate((element: HTMLVideoElement) => element.currentSrc)
    await expect
      .poll(() => readyState(video), { timeout: 30_000 })
      .toBeGreaterThanOrEqual(2)
    const loaded = await source()

    await page.getByRole('button', { name: 'Settings', exact: true }).click()
    await page.getByRole('menuitem', { name: 'Reload stream' }).click()

    // A new media source replaces the first one, and plays.
    await expect.poll(source).not.toBe(loaded)
    await expect
      .poll(() => readyState(video), { timeout: 30_000 })
      .toBeGreaterThanOrEqual(2)
  })

  /** Opens a video whose DASH stream has these audio tracks and two renditions. */
  async function openAudioTracks(page: Page, tracks: AudioTrack[]) {
    await selectSelfHostedProfile(page)
    const calls = await mockAppwriteApi(
      page,
      VIDEO,
      [{ ...RENDITIONS[0], output: VideoOutput.Dash }],
      PROFILES,
      true,
    )
    await page.route('**/outputs/dash/master.mpd*', (route) =>
      route.fulfill({
        status: 200,
        headers: {
          ...corsHeaders(route),
          'content-type': 'application/dash+xml',
        },
        body: audioTracksMpd(tracks),
      }),
    )
    await open(page, `/${VIDEO_ID}`, (page) =>
      page.getByRole('button', { name: 'Settings', exact: true }),
    )
    await expect
      .poll(() => readyState(page.locator('video')), { timeout: 30_000 })
      .toBeGreaterThanOrEqual(2)
    /** Whether the files of the track at this place were asked for. */
    const requested = (track: number) =>
      calls.manifests.some((url) => url.pathname.includes(`/audio${track}/`))
    return { requested }
  }

  const ENGLISH_AND_SPANISH: AudioTrack[] = [
    { language: 'eng' },
    { language: 'spa' },
  ]

  /** Opens a row of the player's settings, once the menu before it has closed. */
  const openSettings = async (page: Page, row: string) => {
    await expect(page.getByRole('menu')).toBeHidden()
    await page.getByRole('button', { name: 'Settings', exact: true }).click()
    await page.getByRole('menuitem', { name: row }).click()
  }

  const option = (page: Page, name: string | RegExp) =>
    page.getByRole('menuitemradio', { name })

  test('switches the audio track of a DASH stream', async ({ page }) => {
    const { requested } = await openAudioTracks(page, ENGLISH_AND_SPANISH)

    await openSettings(page, 'Audio')
    await expect(page.getByRole('menuitemradio')).toHaveCount(2)
    await expect(option(page, 'eng')).toBeChecked()
    expect(requested(1)).toBe(false)

    await option(page, 'spa').click()

    // The other track's files are fetched, and the menu follows what plays.
    await expect.poll(() => requested(1)).toBe(true)
    await openSettings(page, 'Audio')
    await expect(option(page, 'spa')).toBeChecked()
    await expect(option(page, 'eng')).not.toBeChecked()
  })

  // Two tracks of one language are a single track to Shaka unless the
  // manifest titles them, which the server does.
  test('names DASH audio tracks that share a language by their title', async ({
    page,
  }) => {
    const { requested } = await openAudioTracks(page, [
      { language: 'eng', label: 'eng 0' },
      { language: 'eng', label: 'eng 1' },
    ])

    await openSettings(page, 'Audio')
    await expect(page.getByRole('menuitemradio')).toHaveText([
      /^eng 0/,
      /^eng 1/,
    ])
    await expect(option(page, 'eng 0')).toBeChecked()

    await option(page, 'eng 1').click()

    await expect.poll(() => requested(1)).toBe(true)
  })

  // Shaka pairs every video rendition with every audio track. A quality is a
  // rendition, whatever audio plays with it.
  test('lists each quality of a DASH stream once', async ({ page }) => {
    await openAudioTracks(page, ENGLISH_AND_SPANISH)

    await openSettings(page, 'Quality')

    await expect(page.getByRole('menuitemradio')).toHaveText([
      /^Auto/,
      /^108p/,
      /^54p/,
    ])
  })

  test('keeps a locked DASH quality when the audio track changes', async ({
    page,
  }) => {
    const { requested } = await openAudioTracks(page, ENGLISH_AND_SPANISH)

    await openSettings(page, 'Quality')
    await option(page, /^54p/).click()
    await openSettings(page, 'Audio')
    await option(page, 'spa').click()
    await expect.poll(() => requested(1)).toBe(true)

    await openSettings(page, 'Quality')
    await expect(option(page, /^54p/)).toBeChecked()
    await expect(option(page, /^108p/)).not.toBeChecked()
  })
})

import { afterEach, beforeEach, describe, expect, mock, test } from 'bun:test'
import {
  readRuntimeConfigFromEnv,
  serializeRuntimeConfig,
} from '@/lib/runtime-config-shared'
import { trackServerPageview } from '@/lib/server-analytics'

const PLAUSIBLE_URL = 'https://plausible.example.com/api/event'
const APPWRITE_URL =
  'https://fra.cloud.example.com/v1/analytics/properties/web/events'
const KEY = 'server-only-secret'

const APPWRITE_ENV = {
  VITE_APPWRITE_ANALYTICS_ENDPOINT: 'https://fra.cloud.example.com/v1',
  VITE_APPWRITE_ANALYTICS_PROJECT_ID: 'site',
  VITE_APPWRITE_ANALYTICS_PROPERTY_ID: 'web',
  APPWRITE_ANALYTICS_KEY: KEY,
}
const ENV = {
  VITE_PLAUSIBLE_SCRIPT_SRC: 'https://plausible.example.com/js/script.js',
  VITE_CONSOLE_PROFILE: 'cloud',
  TSS_PRERENDERING: '',
  ...APPWRITE_ENV,
}

const realFetch = globalThis.fetch
const realEnv = Object.fromEntries(
  Object.keys(ENV).map((key) => [key, process.env[key]]),
)
const fetchMock = mock((_url: string, _init: RequestInit): Promise<Response> =>
  Promise.resolve(new Response(null, { status: 204 })),
)

function pageRequest(
  headers: Record<string, string> = {},
  path = '/docs/llms.txt?token=t0k3n',
) {
  return new Request(`https://example.com${path}`, {
    headers: {
      'user-agent': 'GPTBot/1.0',
      'x-cdn-client-ip': '203.0.113.7',
      ...headers,
    },
  })
}

const urls = () => fetchMock.mock.calls.map(([url]) => url)
const initFor = (url: string) =>
  fetchMock.mock.calls.find(([called]) => called === url)?.[1]
const bodyFor = (url: string) => JSON.parse(String(initFor(url)?.body))

describe('trackServerPageview', () => {
  beforeEach(() => {
    Object.assign(process.env, ENV)
    fetchMock.mockClear()
    globalThis.fetch = fetchMock as unknown as typeof fetch
  })

  afterEach(() => {
    globalThis.fetch = realFetch
    for (const [key, value] of Object.entries(realEnv)) {
      if (value === undefined) delete process.env[key]
      else process.env[key] = value
    }
  })

  test('sends the visit to Plausible and Appwrite Analytics', () => {
    trackServerPageview(
      pageRequest({ referer: 'https://chatgpt.com/c/1?token=t0k3n' }),
    )

    expect(urls()).toEqual([PLAUSIBLE_URL, APPWRITE_URL])
    expect(bodyFor(PLAUSIBLE_URL)).toEqual({
      name: 'pageview',
      url: 'https://example.com/docs/llms.txt',
      domain: 'example.com',
      referrer: 'https://chatgpt.com/c/1?token=t0k3n',
      props: {
        route: '/docs/llms.txt',
        area: 'docs',
        surface: 'docs',
        format: 'markdown',
        agent: 'gptbot',
        bot: 'agent',
        aiReferrer: 'chatgpt.com',
      },
    })
    expect(initFor(PLAUSIBLE_URL)?.headers).toEqual({
      'Content-Type': 'application/json',
      'User-Agent': 'GPTBot/1.0',
      'X-Forwarded-For': '203.0.113.7',
    })
    expect(initFor(APPWRITE_URL)?.headers).toEqual({
      'Content-Type': 'application/json',
      'X-Appwrite-Project': 'site',
      'X-Appwrite-Key': KEY,
    })
    expect(bodyFor(APPWRITE_URL)).toEqual({
      name: 'pageview',
      url: 'https://example.com/docs/llms.txt',
      referrer: 'https://chatgpt.com/c/1',
      props: [
        ...['route', '/docs/llms.txt'],
        ...['area', 'docs'],
        ...['surface', 'docs'],
        ...['format', 'markdown'],
        ...['agent', 'gptbot'],
        ...['bot', 'agent'],
        ...['aiReferrer', 'chatgpt.com'],
      ],
      ip: '203.0.113.7',
      userAgent: 'GPTBot/1.0',
    })
  })

  test('skips Appwrite Analytics unless endpoint, project, property and key are all set', () => {
    for (const key of Object.keys(APPWRITE_ENV)) {
      Object.assign(process.env, ENV, { [key]: '' })
      trackServerPageview(pageRequest())
    }
    expect(urls()).toEqual(Object.keys(APPWRITE_ENV).map(() => PLAUSIBLE_URL))
  })

  test('skips Appwrite Analytics outside Cloud', () => {
    process.env.VITE_CONSOLE_PROFILE = 'self-hosted'
    trackServerPageview(pageRequest())
    expect(urls()).toEqual([PLAUSIBLE_URL])
  })

  test('sends to Appwrite Analytics without Plausible', () => {
    process.env.VITE_PLAUSIBLE_SCRIPT_SRC = ''
    trackServerPageview(pageRequest())
    expect(urls()).toEqual([APPWRITE_URL])
  })

  test('sends nothing without a visitor IP', () => {
    trackServerPageview(pageRequest({ 'x-cdn-client-ip': '' }))
    expect(urls()).toEqual([])
  })

  test('cuts values to the limits of the events endpoint', () => {
    trackServerPageview(
      pageRequest(
        {
          'user-agent': 'a'.repeat(3000),
          referer: `https://example.org/${'r'.repeat(3000)}`,
        },
        `/docs/${'p'.repeat(300)}.md`,
      ),
    )
    const body = bodyFor(APPWRITE_URL)
    expect(body.props[1]).toHaveLength(255)
    expect(body.userAgent).toHaveLength(2048)
    expect(body.referrer).toHaveLength(2048)
  })

  test('a failed request does not reach the caller', async () => {
    fetchMock.mockImplementation(() => Promise.reject(new Error('offline')))
    expect(() => trackServerPageview(pageRequest())).not.toThrow()
    await new Promise((resolve) => setTimeout(resolve, 0))
    fetchMock.mockImplementation(() =>
      Promise.resolve(new Response(null, { status: 204 })),
    )
  })

  test('the key never enters the runtime config sent to the browser', () => {
    const config = readRuntimeConfigFromEnv(process.env)
    expect(config.appwriteAnalyticsPropertyId).toBe('web')
    expect(serializeRuntimeConfig(config)).not.toContain(KEY)
  })
})

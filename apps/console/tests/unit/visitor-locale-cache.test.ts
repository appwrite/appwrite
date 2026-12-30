import { afterEach, describe, expect, test } from 'bun:test'
import { getLocalePrefetchScript } from '@/lib/locale/prefetch-locale'
import { fetchLocale } from '@/lib/react-query/hooks/locale'
import { RUNTIME_CONFIG_WINDOW_KEY } from '@/lib/runtime-config-shared'

/** The API lets browsers keep a visitor's country for 45 days. */
describe('the visitor country is asked for on every visit', () => {
  const realFetch = globalThis.fetch

  afterEach(() => {
    globalThis.fetch = realFetch
  })

  function recordRequests() {
    const requests: Array<{ url: string; cache?: RequestCache }> = []
    const fetch = async (url: string, init?: RequestInit) => {
      requests.push({ url, cache: init?.cache })
      return Response.json({ countryCode: 'CZ', eu: true })
    }
    return { requests, fetch: fetch as unknown as typeof globalThis.fetch }
  }

  test('by the script in the page', async () => {
    const { requests, fetch } = recordRequests()
    const page: Record<string, unknown> = {
      [RUNTIME_CONFIG_WINDOW_KEY]: { appwriteEndpoint: 'https://api.test/v1/' },
    }
    new Function('window', 'fetch', getLocalePrefetchScript())(page, fetch)

    expect(requests).toEqual([
      { url: 'https://api.test/v1/locale', cache: 'no-store' },
    ])
  })

  test('by the app when the page has no answer', async () => {
    const { requests, fetch } = recordRequests()
    globalThis.fetch = fetch

    expect(await fetchLocale()).toMatchObject({ countryCode: 'CZ' })
    expect(requests.map(({ cache }) => cache)).toEqual(['no-store'])
  })
})

import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import {
  CONSOLE_ROUTE_GROUPS,
  CONSOLE_ROUTE_IDS,
  SHARED_ROUTE_IDS,
  WEBSITE_ROUTE_GROUPS,
  getHostSplitRedirectUrl,
  getRouteZone,
  isConsoleHost,
  readHostSplit,
} from '@/lib/console-host-split'

const split = readHostSplit({
  consoleOrigin: 'https://cloud.appwrite.io',
  websiteOrigin: 'https://appwrite.io',
})

describe('readHostSplit', () => {
  test('is off unless both origins are set', () => {
    expect(readHostSplit({})).toBeNull()
    expect(
      readHostSplit({ consoleOrigin: 'https://cloud.appwrite.io' }),
    ).toBeNull()
    expect(readHostSplit({ websiteOrigin: 'https://appwrite.io' })).toBeNull()
  })

  test('is off for one host, invalid or non-http origins', () => {
    expect(
      readHostSplit({
        consoleOrigin: 'https://appwrite.io',
        websiteOrigin: 'https://appwrite.io/',
      }),
    ).toBeNull()
    expect(
      readHostSplit({
        consoleOrigin: 'http://localhost:3001',
        websiteOrigin: 'http://localhost:3000',
      }),
    ).toBeNull()
    expect(
      readHostSplit({ consoleOrigin: 'cloud', websiteOrigin: 'appwrite.io' }),
    ).toBeNull()
    expect(
      readHostSplit({
        consoleOrigin: 'javascript:alert(1)',
        websiteOrigin: 'https://appwrite.io',
      }),
    ).toBeNull()
  })

  test('keeps only the origins', () => {
    expect(
      readHostSplit({
        consoleOrigin: 'https://cloud.appwrite.io/some/path',
        websiteOrigin: 'https://appwrite.io/',
      }),
    ).toEqual({
      consoleOrigin: 'https://cloud.appwrite.io',
      websiteOrigin: 'https://appwrite.io',
    })
  })
})

describe('getRouteZone', () => {
  test('Console route groups belong on the Console host', () => {
    expect(
      getRouteZone(
        ['__root__', '/_public', '/_public/organizations/$orgId'],
        '/organizations/abc',
      ),
    ).toBe('console')
    expect(
      getRouteZone(['__root__', '/_auth', '/_auth/sign-in'], '/sign-in'),
    ).toBe('console')
  })

  test('the website groups and docs belong on the website host', () => {
    expect(
      getRouteZone(
        ['__root__', '/_marketing', '/_marketing/pricing'],
        '/pricing',
      ),
    ).toBe('website')
    expect(getRouteZone(['__root__', '/docs', '/docs/$'], '/docs/sdks')).toBe(
      'website',
    )
  })

  test('tells the groups apart where they share a first segment', () => {
    expect(
      getRouteZone(
        ['__root__', '/_marketing', '/_marketing/education'],
        '/education',
      ),
    ).toBe('website')
    expect(
      getRouteZone(
        ['__root__', '/_auth', '/_auth/education/join'],
        '/education/join',
      ),
    ).toBe('console')
    expect(
      getRouteZone(['__root__', '/_public', '/_public/rewind'], '/rewind'),
    ).toBe('console')
    expect(
      getRouteZone(
        ['__root__', '/_marketing', '/_marketing/rewind/$cardId'],
        '/rewind/c1',
      ),
    ).toBe('website')
  })

  test('Init stays on the website, though its landing page is a Console-shell route', () => {
    expect(
      getRouteZone(['__root__', '/_public', '/_public/init'], '/init'),
    ).toBe('website')
    expect(
      getRouteZone(
        ['__root__', '/_marketing', '/_marketing/init/$ticketId'],
        '/init/t1',
      ),
    ).toBe('website')
  })

  test('Console pages outside the groups belong on the Console host', () => {
    expect(getRouteZone(['__root__', '/transfer'], '/transfer')).toBe('console')
    expect(
      getRouteZone(['__root__', '/domains/continue'], '/domains/continue'),
    ).toBe('console')
    expect(
      getRouteZone(
        ['__root__', '/_protected', '/_protected/example-protected-route'],
        '/example-protected-route',
      ),
    ).toBe('console')
  })

  test('every page route outside the groups is assigned a host', () => {
    // A new page outside the route groups would otherwise stay on whichever
    // host it was opened on. File and API routes are served on both.
    const tree = readFileSync(
      join(import.meta.dir, '../../src/routeTree.gen.ts'),
      'utf8',
    )
    const byId = /export interface FileRoutesById \{([\s\S]*?)\n\}/.exec(tree)
    expect(byId).not.toBeNull()
    const ids = [...(byId?.[1] ?? '').matchAll(/^\s+'([^']+)':/gm)].map(
      (match) => match[1],
    )
    expect(ids.length).toBeGreaterThan(100)
    const groups = [...CONSOLE_ROUTE_GROUPS, ...WEBSITE_ROUTE_GROUPS, '/_api']
    const unassigned = ids.filter(
      (id) =>
        !groups.some((g) => id === g || id.startsWith(`${g}/`)) &&
        !id.split('/').pop()?.includes('.') &&
        !CONSOLE_ROUTE_IDS.includes(id) &&
        !SHARED_ROUTE_IDS.includes(id),
    )
    expect(unassigned).toEqual([])
  })

  test('`/`, the shared paths and routes outside the groups stay put', () => {
    expect(
      getRouteZone(['__root__', '/_marketing', '/_marketing/'], '/'),
    ).toBeNull()
    expect(
      getRouteZone(['__root__', '/_public', '/_public/debug'], '/debug'),
    ).toBeNull()
    expect(
      getRouteZone(['__root__', '/player/$videoId'], '/player/x'),
    ).toBeNull()
    expect(getRouteZone(['__root__', '/llms.txt'], '/llms.txt')).toBeNull()
    expect(getRouteZone(['__root__', '/_marketingx'], '/x')).toBeNull()
  })
})

describe('getHostSplitRedirectUrl', () => {
  test('sends Console routes on the website host to the Console host', () => {
    expect(
      getHostSplitRedirectUrl(
        split,
        'appwrite.io',
        'console',
        '/organizations/6aecc09500254759c80d',
        '?tab=members',
      ),
    ).toBe(
      'https://cloud.appwrite.io/organizations/6aecc09500254759c80d?tab=members',
    )
  })

  test('sends website routes on the Console host to the website host', () => {
    expect(
      getHostSplitRedirectUrl(
        split,
        'cloud.appwrite.io:443',
        'website',
        '/pricing',
      ),
    ).toBe('https://appwrite.io/pricing')
  })

  test('leaves routes on their own host, other hosts and an off split alone', () => {
    expect(
      getHostSplitRedirectUrl(
        split,
        'cloud.appwrite.io',
        'console',
        '/sign-in',
      ),
    ).toBeNull()
    expect(
      getHostSplitRedirectUrl(split, 'appwrite.io', 'website', '/pricing'),
    ).toBeNull()
    expect(getHostSplitRedirectUrl(split, 'appwrite.io', null, '/')).toBeNull()
    expect(
      getHostSplitRedirectUrl(
        split,
        'console.example.com',
        'console',
        '/sign-in',
      ),
    ).toBeNull()
    expect(
      getHostSplitRedirectUrl(null, 'appwrite.io', 'console', '/sign-in'),
    ).toBeNull()
  })

  test('keeps a path that starts with two slashes on the target host', () => {
    const url = new URL(
      getHostSplitRedirectUrl(
        split,
        'appwrite.io',
        'console',
        '//example.com/x',
        '?y=1',
      ) ?? '',
    )
    expect(url.host).toBe('cloud.appwrite.io')
    expect(url.pathname).toBe('//example.com/x')
    expect(url.search).toBe('?y=1')
  })
})

describe('isConsoleHost', () => {
  test('matches the Console host only, ignoring case and port', () => {
    expect(isConsoleHost(split, 'Cloud.Appwrite.io:443')).toBe(true)
    expect(isConsoleHost(split, 'appwrite.io')).toBe(false)
    expect(isConsoleHost(null, 'cloud.appwrite.io')).toBe(false)
  })
})

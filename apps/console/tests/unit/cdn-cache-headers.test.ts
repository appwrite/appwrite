import { describe, expect, test } from 'bun:test'
import {
  getOnDemandStaticCacheHeaders,
  hasAuthOrDebugCookie,
  isPublicCacheableHtmlRequest,
  PUBLIC_HTML_CACHE_HEADERS,
} from '@/lib/cdn-cache-headers'

const PROD_OPTIONS = {
  selfHosted: false,
  preLaunch: false,
  blogDrafts: false,
} as const

describe('hasAuthOrDebugCookie', () => {
  test('detects all Appwrite auth, device, and debug cookies', () => {
    expect(hasAuthOrDebugCookie('a_session_console=abc123')).toBe(true)
    expect(
      hasAuthOrDebugCookie('foo=1; a_session_console_legacy=xyz; bar=2'),
    ).toBe(true)
    expect(hasAuthOrDebugCookie('a_session_61e71ec784ab=secret')).toBe(true)
    expect(hasAuthOrDebugCookie('a_device_console=dev123')).toBe(true)
    expect(hasAuthOrDebugCookie('debug_console_profile=self-hosted')).toBe(true)
    expect(hasAuthOrDebugCookie('debug_locale_country=IN')).toBe(true)
  })

  test('ignores guest cookies like console_visitor_country', () => {
    expect(hasAuthOrDebugCookie(null)).toBe(false)
    expect(hasAuthOrDebugCookie('')).toBe(false)
    expect(hasAuthOrDebugCookie('console_visitor_country=US')).toBe(false)
    expect(hasAuthOrDebugCookie('theme=dark; foo=a_session_console')).toBe(
      false,
    )
  })
})

describe('isPublicCacheableHtmlRequest', () => {
  test('allows guest GET/HEAD 200 requests on public marketing, product, blog, and docs routes', () => {
    const publicPaths = [
      '/',
      '/home',
      '/pricing',
      '/products/postgres',
      '/docs',
      '/docs/products/auth',
      '/blog',
      '/blog/2',
      '/blog/post/appwrite-is-moving-from-php-to-rust',
      '/changelog',
      '/integrations/nextjs',
      '/alternative-to/supabase',
      '/threads/123',
      '/init',
      '/init/abc',
    ]

    for (const pathname of publicPaths) {
      const req = new Request(`https://appwrite.io${pathname}`, {
        method: 'GET',
        headers: {
          'user-agent': 'Mozilla/5.0 Chrome/131.0',
          cookie: 'console_visitor_country=US',
        },
      })
      expect(isPublicCacheableHtmlRequest(req, 200, PROD_OPTIONS)).toBe(true)
    }

    const headReq = new Request('https://appwrite.io/pricing', {
      method: 'HEAD',
    })
    expect(isPublicCacheableHtmlRequest(headReq, 200, PROD_OPTIONS)).toBe(true)
  })

  test('bypasses cache for any signed-in, device, debug, or Authorization request', () => {
    const cookies = [
      'a_session_console=secret',
      'a_session_console_legacy=secret',
      'a_session_myproject=secret',
      'a_device_console=dev',
      'debug_console_profile=cloud',
      'debug_locale_country=DE',
    ]

    for (const cookie of cookies) {
      for (const pathname of ['/', '/pricing', '/products/postgres', '/docs']) {
        const req = new Request(`https://appwrite.io${pathname}`, {
          headers: { cookie },
        })
        expect(isPublicCacheableHtmlRequest(req, 200, PROD_OPTIONS)).toBe(false)
      }
    }

    const authHeaderReq = new Request('https://appwrite.io/pricing', {
      headers: { authorization: 'Bearer tok' },
    })
    expect(isPublicCacheableHtmlRequest(authHeaderReq, 200, PROD_OPTIONS)).toBe(
      false,
    )
  })

  test('never caches console, auth, API, non-200, POST, or filtered blog requests', () => {
    const privatePaths = [
      '/organizations/org-1',
      '/projects/proj-1/databases',
      '/sign-in',
      '/sign-up',
      '/account',
      '/console',
      '/app',
      '/admin',
      '/v1/account',
      '/blog?search=postgres',
      '/blog?category=engineering',
    ]

    for (const pathname of privatePaths) {
      const req = new Request(`https://appwrite.io${pathname}`)
      expect(isPublicCacheableHtmlRequest(req, 200, PROD_OPTIONS)).toBe(false)
    }

    expect(
      isPublicCacheableHtmlRequest(
        new Request('https://appwrite.io/pricing'),
        404,
        PROD_OPTIONS,
      ),
    ).toBe(false)

    expect(
      isPublicCacheableHtmlRequest(
        new Request('https://appwrite.io/pricing', { method: 'POST' }),
        200,
        PROD_OPTIONS,
      ),
    ).toBe(false)
  })

  test('never caches when self-hosted, pre-launch, or blog-drafts is enabled', () => {
    const req = new Request('https://appwrite.io/pricing')
    expect(
      isPublicCacheableHtmlRequest(req, 200, {
        ...PROD_OPTIONS,
        selfHosted: true,
      }),
    ).toBe(false)
    expect(
      isPublicCacheableHtmlRequest(req, 200, {
        ...PROD_OPTIONS,
        preLaunch: true,
      }),
    ).toBe(false)
    expect(
      isPublicCacheableHtmlRequest(req, 200, {
        ...PROD_OPTIONS,
        blogDrafts: true,
      }),
    ).toBe(false)
  })

  test('bypasses cache for AI agent Markdown negotiation and Accept: text/markdown', () => {
    const agentHome = new Request('https://appwrite.io/', {
      headers: { 'user-agent': 'ChatGPT-User/1.0' },
    })
    expect(isPublicCacheableHtmlRequest(agentHome, 200, PROD_OPTIONS)).toBe(
      false,
    )

    const agentTwin = new Request('https://appwrite.io/pricing', {
      headers: { 'user-agent': 'Claude-User/1.0' },
    })
    expect(isPublicCacheableHtmlRequest(agentTwin, 200, PROD_OPTIONS)).toBe(
      false,
    )

    const acceptMarkdown = new Request('https://appwrite.io/', {
      headers: { accept: 'text/markdown, text/html;q=0.5' },
    })
    expect(
      isPublicCacheableHtmlRequest(acceptMarkdown, 200, PROD_OPTIONS),
    ).toBe(false)
  })
})

describe('cache TTL headers', () => {
  test('uses browser revalidation and 5m edge / 1h SWR for public HTML', () => {
    expect(PUBLIC_HTML_CACHE_HEADERS['Cache-Control']).toBe(
      'public, max-age=0, must-revalidate',
    )
    expect(PUBLIC_HTML_CACHE_HEADERS['Cloudflare-CDN-Cache-Control']).toBe(
      'public, s-maxage=300, stale-while-revalidate=3600',
    )
  })

  test('uses immutable for hashed/versioned assets and 1h browser / 1d edge for unversioned media', () => {
    expect(
      getOnDemandStaticCacheHeaders(
        '/assets/index-Abc12345.js',
        new Request('https://appwrite.io/assets/index-Abc12345.js'),
      ),
    ).toEqual({ 'Cache-Control': 'public, max-age=31536000, immutable' })

    expect(
      getOnDemandStaticCacheHeaders(
        '/images/hero.avif',
        new Request('https://appwrite.io/images/hero.avif?v=2'),
      ),
    ).toEqual({ 'Cache-Control': 'public, max-age=31536000, immutable' })

    expect(
      getOnDemandStaticCacheHeaders(
        '/images/hero.avif',
        new Request('https://appwrite.io/images/hero.avif'),
      ),
    ).toEqual({
      'Cache-Control': 'public, max-age=3600, stale-while-revalidate=3600',
      'CDN-Cache-Control':
        'public, s-maxage=86400, stale-while-revalidate=3600',
      'Cloudflare-CDN-Cache-Control':
        'public, s-maxage=86400, stale-while-revalidate=3600',
    })
  })
})

import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import {
  MARKETING_DOCUMENT_SCROLL_CLASS,
  isMarketingDocumentScroll,
  setMarketingDocumentScroll,
} from '@/lib/layout/marketing-document-scroll'
import {
  shouldUseMarketingDocumentScroll,
  shouldUseMarketingSiteLayout,
} from '@/lib/marketing/marketing-route-shell'
import { isMarketingPage } from '@/lib/marketing/is-marketing-page'
import { isInitialLoaderSkippedRoute } from '@/hooks/use-initial-loader'
import { MARKETING_PAGE_ROUTE_STATIC_DATA } from '@/lib/marketing/route-static-data'
import { ROOT_HOME_ROUTE_ID } from '@/lib/root-guest-redirect'

describe('shouldUseMarketingDocumentScroll', () => {
  const marketingMatch = [{ staticData: MARKETING_PAGE_ROUTE_STATIC_DATA }]
  const guestRootHomeMatch = [
    {
      routeId: ROOT_HOME_ROUTE_ID,
      status: 'success',
      staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
      loaderData: { view: 'home' },
    },
  ]
  const signedInRootHopMatch = [
    {
      routeId: ROOT_HOME_ROUTE_ID,
      status: 'pending',
      staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
    },
  ]

  test('enables document scroll on marketing and regular docs routes', () => {
    const enabledPaths = [
      '/home',
      '/pricing',
      '/products/auth',
      '/alternative-to/supabase',
      '/blog',
      '/blog/post/10-best-mcp-server-client',
      '/changelog',
      '/changelog/entry/2025-01-01',
      '/integrations/nextjs',
      '/threads/123',
      '/docs',
      '/docs/products/auth',
      '/docs/quick-starts',
      '/docs/references/cloud/models/user',
    ]

    for (const pathname of enabledPaths) {
      expect(
        shouldUseMarketingDocumentScroll({
          marketingEnabled: true,
          pathname,
          matches: marketingMatch,
        }),
      ).toBe(true)
    }
  })

  test('enables document scroll on / only when server-rendering the guest homepage', () => {
    expect(
      shouldUseMarketingDocumentScroll({
        marketingEnabled: true,
        pathname: '/',
        matches: guestRootHomeMatch,
      }),
    ).toBe(true)

    expect(
      shouldUseMarketingDocumentScroll({
        marketingEnabled: true,
        pathname: '/',
        matches: signedInRootHopMatch,
      }),
    ).toBe(false)

    expect(
      shouldUseMarketingDocumentScroll({
        marketingEnabled: true,
        pathname: '/',
        matches: [],
      }),
    ).toBe(false)
  })

  test('disables document scroll on API Reference Explorer even with parent docs staticData', () => {
    const explorerPaths = [
      '/docs/references/cloud/client-web/account',
      '/docs/references/1.6.x/server-nodejs/databases',
      '/docs/references/cloud/client-flutter/storage/',
    ]

    for (const pathname of explorerPaths) {
      expect(
        shouldUseMarketingDocumentScroll({
          marketingEnabled: true,
          pathname,
          matches: marketingMatch,
        }),
      ).toBe(false)
    }
  })

  test('disables document scroll on console, auth, redirect-hop, and embed player routes', () => {
    const disabledPaths = [
      '/app',
      '/projects/demo',
      '/organizations/org-1',
      '/console',
      '/console/project-fra-123',
      '/account',
      '/admin',
      '/onboarding',
      '/agent',
      '/assistant',
      '/init',
      '/generator',
      '/upgrade',
      '/debug',
      '/sign-in',
      '/sign-up',
      '/sso',
      '/mfa',
      '/verify-email',
      '/auth/magic-url',
      '/oauth2/consent',
      '/player',
      '/player/video-123',
    ]

    for (const pathname of disabledPaths) {
      expect(
        shouldUseMarketingDocumentScroll({
          marketingEnabled: true,
          pathname,
          matches: [],
        }),
      ).toBe(false)
    }

    expect(
      shouldUseMarketingDocumentScroll({
        marketingEnabled: true,
        pathname: '/sign-in',
        matches: [{ routeId: '/_auth/sign-in' }],
      }),
    ).toBe(false)
  })

  test('disables marketing shell and arms loader while signed-in / redirects to console', () => {
    for (const pathname of [
      '/organizations/org-1',
      '/projects/demo',
      '/account',
    ]) {
      expect(
        shouldUseMarketingSiteLayout({
          marketingEnabled: true,
          pathname,
          matches: signedInRootHopMatch,
        }),
      ).toBe(false)

      expect(
        shouldUseMarketingDocumentScroll({
          marketingEnabled: true,
          pathname,
          matches: signedInRootHopMatch,
        }),
      ).toBe(false)

      expect(
        isMarketingPage({
          pathname,
          matches: signedInRootHopMatch,
        }),
      ).toBe(false)

      expect(isInitialLoaderSkippedRoute(pathname, signedInRootHopMatch)).toBe(
        false,
      )
    }

    expect(
      isMarketingPage({ pathname: '/', matches: signedInRootHopMatch }),
    ).toBe(false)
    expect(isInitialLoaderSkippedRoute('/', signedInRootHopMatch)).toBe(false)
    expect(
      isMarketingPage({ pathname: '/', matches: guestRootHomeMatch }),
    ).toBe(true)
    expect(isInitialLoaderSkippedRoute('/', guestRootHomeMatch)).toBe(true)
  })

  test('disables document scroll when marketing is disabled and route has no marketing staticData', () => {
    expect(
      shouldUseMarketingDocumentScroll({
        marketingEnabled: false,
        pathname: '/pricing',
        matches: [],
      }),
    ).toBe(false)
  })
})

describe('setMarketingDocumentScroll', () => {
  beforeEach(() => {
    GlobalRegistrator.register()
    document.documentElement.className = 'dark'
    document.body.innerHTML = ''
  })

  afterEach(async () => {
    await GlobalRegistrator.unregister()
  })

  test('is an idempotent no-op when class state already matches and preserves theme classes', () => {
    document.documentElement.classList.add(MARKETING_DOCUMENT_SCROLL_CLASS)

    let scrollCalls = 0
    window.scrollTo = (() => {
      scrollCalls += 1
    }) as typeof window.scrollTo

    setMarketingDocumentScroll(true)

    expect(isMarketingDocumentScroll()).toBe(true)
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(scrollCalls).toBe(0)
  })

  test('transfers #main-content scrollTop to window when enabling client-side', () => {
    const main = document.createElement('main')
    main.id = 'main-content'
    main.scrollTop = 640
    document.body.appendChild(main)

    const scrolled: Array<ScrollToOptions | undefined> = []
    window.scrollTo = ((options?: ScrollToOptions) => {
      scrolled.push(options)
    }) as typeof window.scrollTo

    setMarketingDocumentScroll(true)

    expect(isMarketingDocumentScroll()).toBe(true)
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(main.scrollTop).toBe(0)
    expect(scrolled).toEqual([{ top: 640, behavior: 'auto' }])
  })

  test('removes class without stripping theme classes and resets non-zero window scroll', () => {
    document.documentElement.classList.add(MARKETING_DOCUMENT_SCROLL_CLASS)
    Object.defineProperty(window, 'scrollY', {
      configurable: true,
      value: 420,
    })

    const scrolled: Array<ScrollToOptions | undefined> = []
    window.scrollTo = ((options?: ScrollToOptions) => {
      scrolled.push(options)
    }) as typeof window.scrollTo

    setMarketingDocumentScroll(false)

    expect(isMarketingDocumentScroll()).toBe(false)
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(scrolled).toEqual([{ top: 0, behavior: 'auto' }])
  })
})

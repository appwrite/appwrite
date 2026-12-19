import { expect, test } from './fixtures'
import type { Page, Route } from '@playwright/test'

const DELAYED_HYDRATION_PAGES = [
  { name: 'blog post', path: '/blog/post/10-best-mcp-server-client' },
  { name: 'docs article', path: '/docs/products/auth' },
  { name: 'home page', path: '/home' },
] as const

/**
 * Intercepts `/assets/*.js` so SSR HTML + CSS render and paint while React
 * hydration is held back, simulating a slow mobile/Tailscale connection.
 */
async function holdAssetScripts(page: Page) {
  const held: Route[] = []
  let releaseAll!: () => void
  const gate = new Promise<void>((resolve) => {
    releaseAll = resolve
  })

  await page.route('**/assets/*.js*', async (route) => {
    held.push(route)
    await gate
    await route.continue()
  })

  return {
    heldCount: () => held.length,
    release: () => releaseAll(),
  }
}

function collectHydrationAndPageErrors(page: Page) {
  const errors: string[] = []
  page.on('console', (msg) => {
    const text = msg.text()
    // Ignore cross-origin API/CORS/401 network noise against external Appwrite
    // endpoints when running locally; catch all React hydration / runtime errors.
    if (
      /hydrat|did not match|mismatch|Minified React error|Warning:.*server.*client/i.test(
        text,
      )
    ) {
      errors.push(`[console.${msg.type()}] ${text}`)
    }
  })
  page.on('pageerror', (err) => {
    if (/WebGL/i.test(err.message)) return
    errors.push(`[pageerror] ${err.message}`)
  })
  return errors
}

test.describe('marketing document scroll & delayed hydration', () => {
  test('SSR HTML includes marketing-document-scroll only on eligible routes', async ({
    request,
  }) => {
    for (const path of [
      '/home',
      '/blog/post/10-best-mcp-server-client',
      '/docs/products/auth',
    ]) {
      const res = await request.get(path)
      expect(res.status(), path).toBe(200)
      const html = await res.text()
      expect(html, `${path} SSR <html> should have marketing-document-scroll`).toMatch(
        /<html\b[^>]*class="[^"]*\bmarketing-document-scroll\b[^"]*"/,
      )
    }

    for (const path of [
      '/docs/references/cloud/client-web/account',
      '/sign-in',
      '/projects/demo',
      '/player/demo',
      '/',
    ]) {
      const res = await request.get(path)
      expect(res.status(), path).toBe(200)
      const html = await res.text()
      expect(
        html,
        `${path} SSR <html> must NOT have marketing-document-scroll`,
      ).not.toMatch(
        /<html\b[^>]*class="[^"]*\bmarketing-document-scroll\b[^"]*"/,
      )
    }

    // Production `/` SSR: guests get `marketing-document-scroll`; signed-in
    // session cookies render `/` as a client-only console hop without it.
    const guestRootRes = await request.get('/', {
      headers: { host: 'appwrite.io' },
    })
    expect(guestRootRes.status()).toBe(200)
    expect(await guestRootRes.text()).toMatch(
      /<html\b[^>]*class="[^"]*\bmarketing-document-scroll\b[^"]*"/,
    )

    const signedInRootRes = await request.get('/', {
      headers: {
        host: 'appwrite.io',
        cookie: 'a_session_console=test-session',
      },
    })
    expect(signedInRootRes.status()).toBe(200)
    expect(await signedInRootRes.text()).not.toMatch(
      /<html\b[^>]*class="[^"]*\bmarketing-document-scroll\b[^"]*"/,
    )
  })

  for (const { name, path } of DELAYED_HYDRATION_PAGES) {
    test(`preserves pre-hydration scroll and Plausible scroll height on ${name}`, async ({
      page,
    }) => {
      const errors = collectHydrationAndPageErrors(page)
      const scriptGate = await holdAssetScripts(page)

      const navigation = page.goto(path, { waitUntil: 'domcontentloaded' })

      // Wait until SSR HTML and stylesheet have painted while JS bundles remain held.
      await page.waitForFunction(() => {
        const html = document.documentElement
        return (
          html.classList.contains('marketing-document-scroll') &&
          Boolean(document.getElementById('main-content')) &&
          html.scrollHeight > window.innerHeight + 200
        )
      })

      expect(scriptGate.heldCount()).toBeGreaterThan(0)

      // Pre-hydration Plausible scroll-depth invariant + user scrolling down before JS loads.
      const preHydration = await page.evaluate(() => {
        const maxScroll = Math.max(
          0,
          document.documentElement.scrollHeight - window.innerHeight,
        )
        const targetY = Math.min(800, Math.floor(maxScroll * 0.75))
        window.scrollTo(0, targetY)
        return {
          hasClass: document.documentElement.classList.contains(
            'marketing-document-scroll',
          ),
          scrollHeight: document.documentElement.scrollHeight,
          innerHeight: window.innerHeight,
          targetY,
          scrollY: window.scrollY,
        }
      })

      expect(preHydration.hasClass).toBe(true)
      expect(preHydration.scrollHeight).toBeGreaterThan(preHydration.innerHeight)
      expect(preHydration.targetY).toBeGreaterThanOrEqual(400)
      expect(preHydration.scrollY).toBeGreaterThanOrEqual(
        preHydration.targetY - 20,
      )

      // Release JS bundles and let React hydrate completely.
      scriptGate.release()
      await navigation
      await page.waitForLoadState('networkidle')
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      )

      const postHydration = await page.evaluate(() => ({
        hasClass: document.documentElement.classList.contains(
          'marketing-document-scroll',
        ),
        hasThemeClass:
          document.documentElement.classList.contains('dark') ||
          document.documentElement.classList.contains('light'),
        scrollHeight: document.documentElement.scrollHeight,
        innerHeight: window.innerHeight,
        scrollY: window.scrollY,
      }))

      expect(postHydration.hasClass).toBe(true)
      expect(postHydration.hasThemeClass).toBe(true)
      expect(postHydration.scrollHeight).toBeGreaterThan(
        postHydration.innerHeight,
      )
      expect(
        Math.abs(postHydration.scrollY - preHydration.scrollY),
        `scrollY jumped from ${preHydration.scrollY} to ${postHydration.scrollY}`,
      ).toBeLessThanOrEqual(40)
      expect(errors).toEqual([])
    })
  }

  test('keeps hash anchor target anchored across delayed hydration on docs and blog', async ({
    page,
  }) => {
    for (const { path, hash } of [
      { path: '/docs/products/auth', hash: 'built-in-preferences' },
      { path: '/blog/post/10-best-mcp-server-client', hash: '10-best-mcp-servers' },
    ]) {
      const errors = collectHydrationAndPageErrors(page)
      const scriptGate = await holdAssetScripts(page)

      const navigation = page.goto(`${path}#${hash}`, {
        waitUntil: 'domcontentloaded',
      })

      await page.waitForFunction((targetId) => {
        const target = document.getElementById(targetId)
        return (
          document.documentElement.classList.contains(
            'marketing-document-scroll',
          ) &&
          Boolean(target) &&
          window.scrollY > 100
        )
      }, hash)

      expect(scriptGate.heldCount(), `${path}#${hash}`).toBeGreaterThan(0)

      const preHydration = await page.evaluate((targetId) => {
        const target = document.getElementById(targetId)!
        const rect = target.getBoundingClientRect()
        return {
          scrollY: window.scrollY,
          top: rect.top,
          innerHeight: window.innerHeight,
        }
      }, hash)
      expect(preHydration.scrollY, `${path}#${hash} pre-hydration scrollY`).toBeGreaterThan(100)
      expect(preHydration.top, `${path}#${hash} pre-hydration visible`).toBeGreaterThanOrEqual(-10)
      expect(preHydration.top, `${path}#${hash} pre-hydration visible`).toBeLessThan(
        preHydration.innerHeight,
      )

      scriptGate.release()
      await navigation
      await page.waitForLoadState('networkidle')
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      )

      const postHydration = await page.evaluate((targetId) => {
        const target = document.getElementById(targetId)!
        const rect = target.getBoundingClientRect()
        return {
          scrollY: window.scrollY,
          top: rect.top,
          innerHeight: window.innerHeight,
          hasClass: document.documentElement.classList.contains(
            'marketing-document-scroll',
          ),
        }
      }, hash)

      expect(postHydration.hasClass, `${path}#${hash}`).toBe(true)
      expect(postHydration.scrollY, `${path}#${hash} post-hydration scrollY`).toBeGreaterThan(100)
      expect(
        Math.abs(postHydration.scrollY - preHydration.scrollY),
        `${path}#${hash} scrollY jumped from ${preHydration.scrollY} to ${postHydration.scrollY}`,
      ).toBeLessThanOrEqual(60)
      expect(postHydration.top, `${path}#${hash} post-hydration visible`).toBeGreaterThanOrEqual(-10)
      expect(postHydration.top, `${path}#${hash} post-hydration visible`).toBeLessThan(
        postHydration.innerHeight,
      )
      expect(errors, `${path}#${hash} hydration errors`).toEqual([])

      await page.unroute('**/assets/*.js*')
    }
  })

  test('preserves #:~:text= deep-link scroll across delayed hydration', async ({
    page,
  }) => {
    const errors = collectHydrationAndPageErrors(page)
    const scriptGate = await holdAssetScripts(page)

    const navigation = page.goto(
      '/blog/post/10-best-mcp-server-client#:~:text=10%20best%20MCP%20servers',
      { waitUntil: 'domcontentloaded' },
    )

    await page.waitForFunction(
      () =>
        document.documentElement.classList.contains(
          'marketing-document-scroll',
        ) && window.scrollY > 200,
    )
    expect(scriptGate.heldCount()).toBeGreaterThan(0)

    const preY = await page.evaluate(() => window.scrollY)
    scriptGate.release()
    await navigation
    await page.waitForLoadState('networkidle')
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )

    const postY = await page.evaluate(() => window.scrollY)
    expect(postY).toBeGreaterThan(200)
    expect(
      Math.abs(postY - preY),
      `text-fragment scrollY jumped from ${preY} to ${postY}`,
    ).toBeLessThanOrEqual(60)
    expect(errors).toEqual([])
  })

  test('API Reference Explorer keeps nested scroller and client-side transitions toggle cleanly', async ({
    page,
  }) => {
    const errors = collectHydrationAndPageErrors(page)

    // Start on regular docs page (document scroll active).
    await page.goto('/docs/products/auth')
    await page.waitForLoadState('networkidle')

    const docsState = await page.evaluate(() => ({
      hasClass: document.documentElement.classList.contains(
        'marketing-document-scroll',
      ),
      hasDark: document.documentElement.classList.contains('dark'),
      scrollHeight: document.documentElement.scrollHeight,
      innerHeight: window.innerHeight,
    }))
    expect(docsState.hasClass).toBe(true)
    expect(docsState.hasDark).toBe(true)
    expect(docsState.scrollHeight).toBeGreaterThan(docsState.innerHeight)

    // Navigate directly to API Reference Explorer (must NOT have marketing-document-scroll).
    await page.goto('/docs/references/cloud/client-web/account')
    await page.waitForLoadState('networkidle')

    const explorerState = await page.evaluate(() => ({
      hasClass: document.documentElement.classList.contains(
        'marketing-document-scroll',
      ),
      hasDark: document.documentElement.classList.contains('dark'),
      scrollHeight: document.documentElement.scrollHeight,
      innerHeight: window.innerHeight,
    }))
    expect(explorerState.hasClass).toBe(false)
    expect(explorerState.hasDark).toBe(true)
    expect(explorerState.scrollHeight).toBeLessThanOrEqual(
      explorerState.innerHeight + 2,
    )

    // Client-side navigation from API Reference Explorer back to regular docs.
    const authNavLink = page.locator('a[href="/docs/products/auth"]').first()
    await authNavLink.click()
    await expect(page).toHaveURL(/\/docs\/products\/auth/)

    await page.waitForFunction(() =>
      document.documentElement.classList.contains('marketing-document-scroll'),
    )
    const backToDocs = await page.evaluate(() => ({
      hasClass: document.documentElement.classList.contains(
        'marketing-document-scroll',
      ),
      hasDark: document.documentElement.classList.contains('dark'),
      scrollHeight: document.documentElement.scrollHeight,
      innerHeight: window.innerHeight,
    }))
    expect(backToDocs.hasClass).toBe(true)
    expect(backToDocs.hasDark).toBe(true)
    expect(backToDocs.scrollHeight).toBeGreaterThan(backToDocs.innerHeight)

    // Client-side navigation from regular docs to API Reference Explorer.
    const accountRefLink = page
      .locator('a[href*="/docs/references/cloud/client-web/account"]')
      .first()
    if ((await accountRefLink.count()) > 0) {
      await accountRefLink.click()
      await expect(page).toHaveURL(/\/docs\/references\/cloud\/client-web\/account/)
      await page.waitForFunction(
        () =>
          !document.documentElement.classList.contains(
            'marketing-document-scroll',
          ),
      )
      expect(
        await page.evaluate(() =>
          document.documentElement.classList.contains('dark'),
        ),
      ).toBe(true)
    }

    // MarketingScrollToTop resets scroll on actual route change + Marketing -> Sign-in removes class.
    await page.goto('/home')
    await page.waitForLoadState('networkidle')
    await page.evaluate(() => window.scrollTo(0, 800))
    expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(600)

    const pricingLink = page.locator('header a[href="/pricing"]').first()
    await pricingLink.click()
    await expect(page).toHaveURL(/\/pricing/)
    await page.waitForFunction(() => window.scrollY === 0)
    expect(
      await page.evaluate(() => ({
        hasClass: document.documentElement.classList.contains(
          'marketing-document-scroll',
        ),
        hasDark: document.documentElement.classList.contains('dark'),
      })),
    ).toEqual({ hasClass: true, hasDark: true })

    // Navigate Marketing -> /sign-in (removes marketing-document-scroll, preserves theme).
    const signInLink = page.locator('a[href="/sign-in"]').first()
    await signInLink.click()
    await expect(page).toHaveURL(/\/sign-in/)
    await page.waitForFunction(
      () =>
        !document.documentElement.classList.contains(
          'marketing-document-scroll',
        ),
    )
    expect(
      await page.evaluate(() =>
        document.documentElement.classList.contains('dark'),
      ),
    ).toBe(true)

    expect(errors).toEqual([])
  })
})

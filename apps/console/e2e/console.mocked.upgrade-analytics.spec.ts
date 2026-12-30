import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { RUNTIME_CONFIG_WINDOW_KEY } from '../src/lib/runtime-config-shared'
import {
  UPGRADE_COLUMN_TEST,
  getAbTestReportedId,
  getAbTestVariant,
} from '../src/lib/ab-tests'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Upgrade page analytics (mocked API). The page's lifecycle events, and the
 * clicks on it, must carry where the visit came from and how it ended: the
 * daily upgrade page report is built from nothing else.
 */

const ORG_ID = 'org-upgrade'
const CARD_ID = 'card-visa'

const ORGANIZATION = {
  $id: ORG_ID,
  name: 'Upgrade Org',
  billingPlan: 'tier-0',
  paymentMethodId: CARD_ID,
}

const FREE_PLAN = {
  $id: 'tier-0',
  name: 'Free',
  desc: 'For personal hobby projects',
  order: 0,
  price: 0,
  selfService: true,
}

const PRO_PLAN = {
  $id: 'tier-1',
  name: 'Pro',
  desc: 'For production applications',
  order: 1,
  price: 25,
  selfService: true,
}

const CARD = {
  $id: CARD_ID,
  providerMethodId: 'pm_visa',
  last4: '4242',
  brand: 'visa',
  expiryMonth: 12,
  expiryYear: 2030,
  name: 'Ola Owner',
}

type Captured = [string, Record<string, unknown> | undefined]

/**
 * Turns analytics on with a Plausible stub that records calls. Calls are kept
 * in sessionStorage so a full page load (the tagged link below) keeps them.
 */
async function captureAnalytics(page: Page) {
  await page.route('https://plausible.test/**', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: '' }),
  )
  await page.addInitScript((key) => {
    let config: Record<string, unknown> | undefined
    Object.defineProperty(window, key, {
      configurable: true,
      get: () => config,
      set: (value: Record<string, unknown>) => {
        config = {
          ...value,
          plausibleScriptSrc: 'https://plausible.test/js/script.js',
        }
      },
    })
    Object.assign(window, {
      plausible: (
        name: string,
        options?: { props?: Record<string, unknown> },
      ) => {
        const events = JSON.parse(
          sessionStorage.getItem('__analytics') ?? '[]',
        ) as unknown[]
        events.push([name, options?.props])
        sessionStorage.setItem('__analytics', JSON.stringify(events))
      },
    })
  }, RUNTIME_CONFIG_WINDOW_KEY)
}

async function capturedEvents(page: Page): Promise<Captured[]> {
  try {
    return await page.evaluate(
      () =>
        JSON.parse(sessionStorage.getItem('__analytics') ?? '[]') as Captured[],
    )
  } catch {
    // The page is navigating; the next poll reads the new document.
    return []
  }
}

async function waitForEvent(page: Page, name: string) {
  await expect
    .poll(async () => (await capturedEvents(page)).map(([event]) => event), {
      timeout: 30_000,
    })
    .toContain(name)
}

function propsOf(events: Captured[], name: string) {
  return events.filter(([event]) => event === name).map(([, props]) => props)
}

function accountResponse(): Models.User<Models.Preferences> {
  const now = new Date().toISOString()
  return {
    $id: 'user-owner',
    name: 'Ola Owner',
    email: 'ola.owner@example.com',
    $createdAt: now,
    $updatedAt: now,
    registration: now,
    status: true,
    labels: [],
    passwordUpdate: now,
    phone: '',
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: {},
    targets: [],
    accessedAt: now,
  }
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
      requested ?? 'content-type,x-appwrite-project,x-appwrite-response-format',
  }
}

/** An org with a saved card; the price estimate fails, the upgrade works. */
async function mockAppwriteApi(page: Page, initialPlan = FREE_PLAN.$id) {
  let plan = initialPlan
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const method = request.method()
    const headers = corsHeaders(route)
    if (method === 'OPTIONS') return route.fulfill({ status: 204, headers })

    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    const path = appwriteApiPath(request.url())
    const organization = () => ({ ...ORGANIZATION, billingPlan: plan })

    if (path === `/organizations/${ORG_ID}/plan/estimations`) {
      return json(500, {
        message: 'Server error',
        code: 500,
        type: 'general_unknown',
      })
    }
    if (method === 'PATCH' && path === `/organizations/${ORG_ID}/plan`) {
      plan = PRO_PLAN.$id
      return json(200, organization())
    }
    if (path === `/organizations/${ORG_ID}/validate`) {
      return json(200, organization())
    }
    if (method !== 'GET') return json(404, { code: 404, message: 'Not found' })

    if (path === '/account') return json(200, accountResponse())
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/payment-methods') {
      return json(200, { total: 1, paymentMethods: [CARD] })
    }
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [organization()] })
    }
    if (path === `/organizations/${ORG_ID}`) return json(200, organization())
    if (path === `/organizations/${ORG_ID}/plan`) {
      return json(200, plan === PRO_PLAN.$id ? PRO_PLAN : FREE_PLAN)
    }
    const offeredPlan = [FREE_PLAN, PRO_PLAN].find(
      (item) => path === `/console/plans/${item.$id}`,
    )
    if (offeredPlan) return json(200, offeredPlan)
    if (path === '/organization/projects') {
      return json(200, { total: 0, projects: [] })
    }
    return json(404, { code: 404, message: 'Not found' })
  })
}

test.describe('upgrade page analytics', () => {
  test.beforeEach(async ({ page }) => {
    await captureAnalytics(page)
    await mockAppwriteApi(page)
  })

  test('a visit from outside the Console is followed from view to completed upgrade', async ({
    page,
  }) => {
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await waitForEvent(page, 'Upgrade Page Viewed')

    // Pro's card opens the checkout, where the saved card is already picked.
    await page.locator('[data-analytics="upgrade-select-pro"]').click()
    await waitForEvent(page, 'Upgrade Page Estimate Failed')
    // The plan cards must not come back once the plan changes.
    await page.evaluate(() => {
      const state = window as Window & { __plansShown?: boolean }
      state.__plansShown = false
      new MutationObserver(() => {
        if (document.querySelector('[data-analytics^="upgrade-select-"]')) {
          state.__plansShown = true
        }
      }).observe(document.body, { childList: true, subtree: true })
    })
    await page.locator('[data-analytics="upgrade-submit"]').click()
    await waitForEvent(page, 'Upgrade Page Completed')
    await expect(
      page.getByRole('heading', { name: `${ORGANIZATION.name} is on Pro` }),
    ).toBeVisible()
    expect(
      await page.evaluate(
        () => (window as Window & { __plansShown?: boolean }).__plansShown,
      ),
    ).toBe(false)

    const events = await capturedEvents(page)
    const context = {
      source: 'external',
      from: 'none',
      mode: 'change',
      from_plan: 'free',
      // The A/B test the page reports, as it stands today.
      experiment: getAbTestReportedId(UPGRADE_COLUMN_TEST),
      variant: getAbTestVariant(UPGRADE_COLUMN_TEST, 'user-owner', null),
      route: '/upgrade',
    }
    expect(propsOf(events, 'Upgrade Page Viewed')).toEqual([
      expect.objectContaining({
        ...context,
        action: 'upgrade-page-viewed',
        preselected: 'none',
        has_card: true,
        has_coupon: false,
      }),
    ])
    expect(propsOf(events, 'Upgrade Page Viewed')[0]?.load).toMatch(
      /^(<1s|1-2s|2-4s|4-8s|8s\+)$/,
    )
    expect(propsOf(events, 'Upgrade Page Plan Selected')).toContainEqual(
      expect.objectContaining({
        ...context,
        to_plan: 'pro',
        direction: 'upgrade',
      }),
    )
    expect(propsOf(events, 'Upgrade Page Estimate Failed')).toContainEqual(
      expect.objectContaining({ ...context, reason: 'general_unknown' }),
    )
    // Clicks on the page carry the same context.
    expect(propsOf(events, 'Upgrade Select Pro Clicked')).toContainEqual(
      expect.objectContaining({ source: 'external', mode: 'change' }),
    )
    expect(propsOf(events, 'Upgrade Page Submitted')).toEqual([
      expect.objectContaining({
        ...context,
        to_plan: 'pro',
        direction: 'upgrade',
        has_coupon: false,
        has_budget: false,
        has_tax_id: false,
      }),
    ])
    expect(propsOf(events, 'Upgrade Page Completed')).toEqual([
      expect.objectContaining({
        ...context,
        to_plan: 'pro',
        direction: 'upgrade',
        authenticated: false,
        via: 'page',
        duration: '<30s',
      }),
    ])

    // The completion screen waits for a choice, then opens it.
    await page.getByRole('link', { name: 'Go to billing' }).click()
    await page.waitForURL(`**/organizations/${ORG_ID}/settings/billing`)
    await page.waitForTimeout(500)
    const after = await capturedEvents(page)
    expect(propsOf(after, 'Upgrade Done Billing Clicked')).toContainEqual(
      expect.objectContaining({ source: 'external', mode: 'change' }),
    )
    expect(propsOf(after, 'Upgrade Page Left')).toEqual([])
  })

  test('back into the page is a new visit by history, from the page before', async ({
    page,
  }) => {
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await waitForEvent(page, 'Upgrade Page Viewed')

    // Leave the page in the Console, then come back with the browser.
    await page.getByRole('button', { name: 'Close wizard' }).click()
    await page.waitForURL((url) => url.pathname !== '/upgrade')
    await waitForEvent(page, 'Upgrade Page Left')
    const left = new URL(page.url()).pathname
    await page.evaluate(() => sessionStorage.removeItem('__analytics'))
    await page.goBack()
    await waitForEvent(page, 'Upgrade Page Viewed')

    expect(left).toBe(`/organizations/${ORG_ID}/settings/billing`)
    expect(propsOf(await capturedEvents(page), 'Upgrade Page Viewed')).toEqual([
      expect.objectContaining({
        source: 'history',
        from: '/organizations/$orgId/settings/billing',
        from_plan: 'free',
      }),
    ])
  })

  test('a tagged button is the source, and leaving says how far the visit got', async ({
    page,
  }) => {
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await waitForEvent(page, 'Upgrade Page Viewed')
    await page.evaluate(() => sessionStorage.removeItem('__analytics'))

    // A tagged entry point elsewhere in the Console, opening the page anew,
    // clicked on its icon: the click lands on the SVG, not the link.
    await page.evaluate((orgId) => {
      const link = document.createElement('a')
      link.href = `/upgrade?orgId=${orgId}`
      link.dataset.analytics = 'header-upgrade'
      link.style.cssText =
        'position:fixed;top:0;left:0;z-index:2147483647;display:block'
      link.innerHTML =
        '<svg id="upgrade-icon" width="40" height="40"><rect width="40" height="40" /></svg>'
      document.body.append(link)
    }, ORG_ID)
    await page.locator('#upgrade-icon').click()
    await waitForEvent(page, 'Upgrade Page Viewed')

    await page.getByRole('button', { name: 'Close wizard' }).click()
    // The first visit left when the link reloaded the page; then this one.
    await expect
      .poll(
        async () =>
          propsOf(await capturedEvents(page), 'Upgrade Page Left').length,
        { timeout: 30_000 },
      )
      .toBe(2)

    const events = await capturedEvents(page)
    expect(propsOf(events, 'Upgrade Page Viewed')).toEqual([
      expect.objectContaining({
        source: 'header-upgrade',
        from: 'none',
        from_plan: 'free',
      }),
    ])
    expect(propsOf(events, 'Upgrade Cancel Clicked')).toContainEqual(
      expect.objectContaining({ source: 'header-upgrade' }),
    )
    // Both left at the plan cards, before picking a plan.
    const left = {
      action: 'upgrade-page-left',
      stage: 'viewed',
      blocker: 'no_plan',
      duration: '<30s',
    }
    expect(propsOf(events, 'Upgrade Page Left')).toEqual([
      expect.objectContaining({ ...left, source: 'external' }),
      expect.objectContaining({ ...left, source: 'header-upgrade' }),
    ])
  })
})

test.describe('upgrade page downgrade', () => {
  test.beforeEach(async ({ page }) => {
    await captureAnalytics(page)
    await mockAppwriteApi(page, PRO_PLAN.$id)
  })

  test('the plan change wizard carries on the visit of the plan cards', async ({
    page,
  }) => {
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await waitForEvent(page, 'Upgrade Page Viewed')

    // Free's card hands the downgrade to the plan change wizard.
    await page.locator('[data-analytics="upgrade-select-free"]').click()
    await page.waitForURL(/plan=tier-0/)
    await expect(
      page.getByRole('button', { name: 'Close wizard' }),
    ).toBeVisible()
    await page.waitForTimeout(500)

    // Test for SUCCESS: one visit, still open, with its source.
    let events = await capturedEvents(page)
    expect(propsOf(events, 'Upgrade Page Viewed')).toEqual([
      expect.objectContaining({ source: 'external', from_plan: 'pro' }),
    ])
    expect(propsOf(events, 'Upgrade Page Left')).toEqual([])

    // Test for SUCCESS: leaving from the wizard ends that same visit.
    await page.getByRole('button', { name: 'Close wizard' }).click()
    await expect
      .poll(
        async () =>
          propsOf(await capturedEvents(page), 'Upgrade Page Left').length,
        { timeout: 30_000 },
      )
      .toBe(1)
    events = await capturedEvents(page)
    expect(propsOf(events, 'Upgrade Page Viewed')).toHaveLength(1)
    expect(propsOf(events, 'Upgrade Page Left')).toEqual([
      expect.objectContaining({ source: 'external', from_plan: 'pro' }),
    ])
  })
})

test.describe('upgrade page close', () => {
  test.beforeEach(async ({ page }) => {
    await captureAnalytics(page)
    await mockAppwriteApi(page)
  })

  // Without an organization the close goes back in the Console, and the
  // plan cards and the checkout are both /upgrade: it must leave the page,
  // never step between them.
  test('closing a new organization checkout leaves the page', async ({
    page,
  }) => {
    const leftUpgrade = (url: URL) => url.pathname !== '/upgrade'
    const close = page.getByRole('button', { name: 'Close wizard' })
    const pro = page.locator('[data-analytics="upgrade-select-pro"]')

    // Test for SUCCESS: closed from the checkout.
    await page.goto('/upgrade')
    await pro.click()
    await page.waitForURL(/step=checkout/)
    await close.click()
    await page.waitForURL(leftUpgrade)

    // Test for SUCCESS: closed from the plan cards, back from the checkout.
    await page.goto('/upgrade')
    await pro.click()
    await page.waitForURL(/step=checkout/)
    await page.getByRole('button', { name: 'Back to plans' }).click()
    await expect(pro).toBeVisible()
    await close.click()
    await page.waitForURL(leftUpgrade)
  })
})

type XAdsCall = [string, string, Record<string, unknown> | undefined]

/**
 * Cloud profile with the X pixel stubbed: `twq` calls are kept in
 * sessionStorage. The fixture already serves the ad scripts as empty files.
 */
async function captureXAds(page: Page, consent: boolean) {
  await page.addInitScript((analytics) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { analytics: true } }),
    )
    window.localStorage.setItem(
      'console.cookieConsent',
      JSON.stringify({
        version: 3,
        analytics,
        updatedAt: new Date().toISOString(),
      }),
    )
    Object.assign(window, {
      twq: (...args: unknown[]) => {
        const calls = JSON.parse(
          sessionStorage.getItem('__twq') ?? '[]',
        ) as unknown[]
        calls.push(args)
        sessionStorage.setItem('__twq', JSON.stringify(calls))
      },
    })
  }, consent)
}

async function xAdsCalls(page: Page): Promise<XAdsCall[]> {
  return page.evaluate(
    () => JSON.parse(sessionStorage.getItem('__twq') ?? '[]') as XAdsCall[],
  )
}

async function upgradeToPro(page: Page) {
  await page.goto(`/upgrade?orgId=${ORG_ID}`)
  await waitForEvent(page, 'Upgrade Page Viewed')
  await page.locator('[data-analytics="upgrade-select-pro"]').click()
  await waitForEvent(page, 'Upgrade Page Estimate Failed')
  await page.locator('[data-analytics="upgrade-submit"]').click()
  await waitForEvent(page, 'Upgrade Page Completed')
}

test.describe('upgrade X pixel', () => {
  test.beforeEach(async ({ page }) => {
    await captureAnalytics(page)
    await mockAppwriteApi(page)
  })

  test('a completed upgrade is one checkout and one purchase, with the plan price', async ({
    page,
  }) => {
    await captureXAds(page, true)
    await upgradeToPro(page)

    // Test for SUCCESS: the pixel is configured and each event sent once.
    await expect
      .poll(async () =>
        (await xAdsCalls(page)).filter(([kind]) => kind === 'event'),
      )
      .toEqual([
        [
          'event',
          'tw-o798a-rnd5i',
          { conversion_id: 'checkout_user-owner', value: 25, currency: 'USD' },
        ],
        [
          'event',
          'tw-o798a-rnd2m',
          { conversion_id: `purchase_${ORG_ID}`, value: 25, currency: 'USD' },
        ],
      ])
    expect(await xAdsCalls(page)).toContainEqual(['config', 'o798a'])
  })

  test('nothing reaches X without cookie consent', async ({ page }) => {
    await captureXAds(page, false)
    await upgradeToPro(page)
    await page.waitForTimeout(1_000)

    // Test for FAILURE: no config and no purchase.
    expect(await xAdsCalls(page)).toEqual([])
  })
})

import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Prices by country (mocked API): pounds in the UK, euros in the EU and where
 * the euro is the currency, dollars elsewhere. Cloud decides whether an
 * organization may change currency, so these follow the currency each request
 * asks for.
 */

const ORG_ID = 'org-currency'
const COUPON = 'WELCOME50'

type Currency = 'USD' | 'GBP' | 'EUR'

const PLANS = [
  {
    $id: 'tier-0',
    name: 'Free',
    order: 0,
    prices: { USD: 0, GBP: 0, EUR: 0 },
  },
  {
    $id: 'tier-1-1',
    name: 'Start',
    order: 5,
    prices: { USD: 10 },
    eligibleCountries: ['IN'],
  },
  {
    $id: 'tier-1-1-annual',
    name: 'Start (annual)',
    order: 5,
    prices: { USD: 96 },
    eligibleCountries: ['IN'],
  },
  {
    $id: 'tier-1',
    name: 'Pro',
    order: 10,
    prices: { USD: 25, GBP: 20, EUR: 23 },
  },
  {
    $id: 'tier-1-annual',
    name: 'Pro (annual)',
    order: 10,
    prices: { USD: 240, GBP: 192, EUR: 228 },
  },
].map((plan) => ({
  ...plan,
  prices: plan.prices as Record<string, number>,
  price: plan.prices.USD,
  currency: 'USD',
  desc: `The ${plan.name} plan`,
  selfService: true,
}))

const CARD = {
  $id: 'card-visa',
  providerMethodId: 'pm_visa',
  last4: '4242',
  brand: 'visa',
  expiryMonth: 12,
  expiryYear: 2030,
  name: 'Ola Owner',
}

type PlanRequest = {
  billingPlan?: string
  currency?: Currency
  couponId?: string
}

function corsHeaders(route: Route): Record<string, string> {
  const headers = route.request().headers()
  return {
    'access-control-allow-origin': headers['origin'] ?? 'http://localhost:4173',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      headers['access-control-request-headers'] ?? 'content-type',
  }
}

/** Returns every plan change and estimate sent to the API. */
async function mockAppwriteApi(
  page: Page,
  {
    countryCode,
    organizationCurrency = 'USD',
    locked = false,
    hold = {},
  }: {
    countryCode: string
    organizationCurrency?: Currency
    locked?: boolean
    /** Answers a path only once its promise settles. */
    hold?: Record<string, Promise<unknown>>
  },
) {
  let billingPlan = 'tier-0'
  let billingCurrency = organizationCurrency
  const changes: PlanRequest[] = []
  const estimates: PlanRequest[] = []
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
    if (path === `/organizations/${ORG_ID}/plan/estimations`) {
      estimates.push(JSON.parse(request.postData() ?? '{}') as PlanRequest)
    }
    await hold[path]
    const organization = () => ({
      $id: ORG_ID,
      name: 'Currency Org',
      billingPlan,
      billingPlanId: billingPlan,
      billingCurrency,
      paymentMethodId: CARD.$id,
    })
    const body = () => JSON.parse(request.postData() ?? '{}') as PlanRequest
    /** As Cloud: a paid organization keeps its currency, coupons are in USD. */
    const refusal = ({ currency = 'USD', couponId }: PlanRequest) => {
      if (locked && currency !== billingCurrency) {
        return json(409, {
          code: 409,
          type: 'billing_currency_locked',
          message: 'The billing currency can no longer be changed.',
        })
      }
      if (couponId && currency !== 'USD') {
        return json(400, {
          code: 400,
          type: 'general_argument_invalid',
          message: `Coupon ${couponId} is not available in ${currency}.`,
        })
      }
      return null
    }

    if (path === `/organizations/${ORG_ID}/plan/estimations`) {
      const asked = body()
      const refused = refusal(asked)
      if (refused) return refused
      const currency = asked.currency ?? 'USD'
      const plan = PLANS.find((item) => item.$id === asked.billingPlan)!
      const price = plan.prices[currency]
      const credit = asked.couponId ? 50 : 0
      return json(200, {
        currency,
        amount: price,
        grossAmount: price - credit,
        credits: credit,
        items: [{ label: `${plan.name} plan`, value: price }],
        discounts: credit ? [{ label: 'Credits', value: credit }] : [],
        recurringCharge: price,
        recurringInterval: plan.$id.endsWith('-annual') ? 'P1Y' : 'P30D',
      })
    }
    if (method === 'PATCH' && path === `/organizations/${ORG_ID}/plan`) {
      const asked = body()
      const refused = refusal(asked)
      if (refused) return refused
      changes.push(asked)
      billingPlan = asked.billingPlan ?? billingPlan
      billingCurrency = asked.currency ?? 'USD'
      return json(200, organization())
    }
    if (method === 'POST' && path === '/organizations') {
      const asked = body()
      changes.push(asked)
      billingPlan = asked.billingPlan ?? billingPlan
      billingCurrency = asked.currency ?? 'USD'
      return json(201, organization())
    }
    if (
      method === 'PATCH' &&
      path === '/organizations/estimations/create-organization'
    ) {
      const asked = body()
      estimates.push(asked)
      const currency = asked.currency ?? 'USD'
      const plan = PLANS.find((item) => item.$id === asked.billingPlan)!
      return json(200, {
        currency,
        amount: plan.prices[currency],
        grossAmount: plan.prices[currency],
        items: [{ label: `${plan.name} plan`, value: plan.prices[currency] }],
        discounts: [],
        recurringCharge: plan.prices[currency],
      })
    }
    if (path === `/organizations/${ORG_ID}/validate`) {
      return json(200, organization())
    }
    if (method !== 'GET') return json(404, { code: 404, message: 'Not found' })

    if (path === '/locale') return json(200, { countryCode, eu: false })
    if (path === '/account') {
      const now = new Date().toISOString()
      return json(200, {
        $id: 'user-owner',
        name: 'Ola Owner',
        email: 'ola.owner@example.com',
        $createdAt: now,
        $updatedAt: now,
        registration: now,
        status: true,
        labels: [],
        emailVerification: true,
        mfa: false,
        prefs: {},
        targets: [],
      })
    }
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/payment-methods') {
      return json(200, { total: 1, paymentMethods: [CARD] })
    }
    if (path === `/account/coupons/${COUPON}`) {
      return json(200, {
        $id: COUPON,
        code: COUPON,
        credits: 50,
        validity: 0,
        status: 'active',
      })
    }
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [organization()] })
    }
    if (path === `/organizations/${ORG_ID}`) return json(200, organization())
    if (path === `/organizations/${ORG_ID}/plan`) {
      return json(
        200,
        PLANS.find((item) => item.$id === billingPlan),
      )
    }
    const plan = PLANS.find((item) => path === `/console/plans/${item.$id}`)
    if (plan) return json(200, plan)
    if (path === '/organization/projects') {
      return json(200, { total: 0, projects: [] })
    }
    return json(404, { code: 404, message: 'Not found' })
  })
  return { changes, estimates }
}

/** A promise to hold a response on, and what lets it go. */
function gate() {
  let open = () => {}
  const opened = new Promise<void>((resolve) => {
    open = resolve
  })
  return { opened, open }
}

const proCta = (page: Page) =>
  page.locator('[data-analytics="upgrade-select-pro"]')
const interval = (page: Page, name: 'Annual' | 'Monthly') =>
  page
    .getByRole('radiogroup', { name: 'Billing interval' })
    .getByRole('radio', { name })

const VISITORS = [
  {
    countryCode: 'GB',
    currency: 'GBP',
    annual: '£16',
    monthly: '£20',
    total: '£192',
    savings: 'Save 20%',
    tier: '£8/mo',
    bandwidth: '£12 per 100GB / month',
    others: ['$', '€'],
  },
  {
    countryCode: 'DE',
    currency: 'EUR',
    annual: '€19',
    monthly: '€23',
    total: '€228',
    savings: 'Save 17%',
    tier: '€9/mo',
    bandwidth: '€14 per 100GB / month',
    others: ['$', '£'],
  },
  {
    // In the EU, with a currency Cloud has no prices in.
    countryCode: 'SE',
    currency: 'EUR',
    annual: '€19',
    monthly: '€23',
    total: '€228',
    savings: 'Save 17%',
    tier: '€9/mo',
    bandwidth: '€14 per 100GB / month',
    others: ['$', '£'],
  },
  {
    // In Europe, outside the EU.
    countryCode: 'CH',
    currency: 'USD',
    annual: '$20',
    monthly: '$25',
    total: '$240',
    savings: 'Save 20%',
    tier: '$10/mo',
    bandwidth: '$15 per 100GB / month',
    others: ['£', '€'],
  },
]

test.describe('prices by country', () => {
  for (const visitor of VISITORS) {
    test(`the pricing page is in ${visitor.currency} from ${visitor.countryCode}`, async ({
      page,
    }) => {
      await mockAppwriteApi(page, visitor)
      await page.goto('/pricing')

      // Test for SUCCESS: the hero card and the closing card.
      await expect(
        page.getByText(visitor.monthly, { exact: true }),
      ).toHaveCount(2)
      await expect(interval(page, 'Annual')).toContainText(visitor.savings)
      // Database tiers and the comparison table.
      await expect(
        page.getByText(visitor.tier, { exact: true }).first(),
      ).toBeVisible()
      await expect(
        page.getByText(visitor.bandwidth, { exact: true }).first(),
      ).toBeVisible()
      await interval(page, 'Annual').click()
      await expect(page.getByText(visitor.annual, { exact: true })).toHaveCount(
        2,
      )
      await expect(
        page.getByText(`${visitor.total} billed annually`),
      ).toHaveCount(2)

      // Test for FAILURE: no amount in another currency, except extra users,
      // which Cloud prices in dollars only, and a bank rule set in dollars.
      const text = (await page.locator('main').innerText())
        .split('\n')
        .filter(
          (line) =>
            !line.includes('per 1,000 users') &&
            !line.includes('verification for up to $150'),
        )
        .join('\n')
      for (const symbol of visitor.others) expect(text).not.toContain(symbol)
    })
  }

  test('the pricing page shows plans, currency and savings together', async ({
    page,
  }) => {
    const locale = gate()
    await mockAppwriteApi(page, {
      countryCode: 'DE',
      hold: { '/locale': locale.opened },
    })
    await page.goto('/pricing')

    // Test for FAILURE: nothing that depends on the country shows before it.
    const savings = interval(page, 'Annual').getByText('Save', { exact: false })
    const tier = page
      .getByText('per database')
      .filter({ hasText: '/mo' })
      .first()
    await expect(savings).toHaveCSS('opacity', '0')
    await expect(tier).toHaveCSS('opacity', '0')
    await expect(page.getByText('Billed monthly', { exact: true })).toHaveCount(
      0,
    )
    const room = await interval(page, 'Annual').boundingBox()

    // Test for SUCCESS: it all shows on the one answer, and nothing moves.
    locale.open()
    await expect(page.getByText('€23', { exact: true })).toHaveCount(2)
    await expect(savings).toHaveText('Save 17%')
    await expect(savings).toHaveCSS('opacity', '1')
    await expect(tier).toHaveText('From €9/mo per database')
    await expect(tier).toHaveCSS('opacity', '1')
    expect(await interval(page, 'Annual').boundingBox()).toEqual(room)
  })

  test('product pages quote their prices in pounds in the UK', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { countryCode: 'GB' })
    await page.goto('/products/postgres')

    // The hero stat and the first tier; the answer is read without opening it.
    await expect(page.getByText('£8/mo', { exact: true })).toHaveCount(2)
    await expect(page.getByText('from £8/mo per database')).toHaveCount(1)
    await expect(page.getByText('$10/mo', { exact: false })).toHaveCount(0)
  })

  test('a UK organization upgrades in pounds', async ({ page }) => {
    const { changes } = await mockAppwriteApi(page, { countryCode: 'GB' })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await expect(page.getByText('£20', { exact: true })).toBeVisible()
    await expect(
      page.getByText('Billed monthly', { exact: true }),
    ).toBeVisible()
    await proCta(page).click()
    await expect(
      page.getByText('Then £20.00 / month', { exact: false }),
    ).toBeVisible()
    await page
      .getByRole('button', { name: 'Upgrade to Pro · Pay £20.00' })
      .click()
    await expect(page.getByText('Currency Org is on Pro')).toBeVisible()
    expect(changes).toEqual([
      expect.objectContaining({
        billingPlan: 'tier-1',
        currency: 'GBP',
      }),
    ])
  })

  test('the upgrade page asks about pounds while the organization loads', async ({
    page,
  }) => {
    const organization = gate()
    const { estimates } = await mockAppwriteApi(page, {
      countryCode: 'GB',
      hold: { [`/organizations/${ORG_ID}`]: organization.opened },
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await expect
      .poll(() => estimates.map((asked) => asked.currency))
      .toEqual(['GBP'])
    organization.open()
    await expect(page.getByText('£20', { exact: true })).toBeVisible()
    expect(estimates).toHaveLength(1)
  })

  test('an organization in pounds does not wait to hear about pounds', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      countryCode: 'GB',
      organizationCurrency: 'GBP',
      hold: { [`/organizations/${ORG_ID}/plan/estimations`]: gate().opened },
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await expect(page.getByText('£20', { exact: true })).toBeVisible()
  })

  test('a new euro organization is created in euros', async ({ page }) => {
    const { changes, estimates } = await mockAppwriteApi(page, {
      countryCode: 'NL',
    })
    await page.goto('/upgrade')

    await expect(page.getByText('€23', { exact: true })).toBeVisible()
    await proCta(page).click()
    await page.getByLabel('Organization name').fill('Currency Org')
    await page.getByRole('button', { name: /Pay €23\.00/ }).click()
    await expect
      .poll(() => changes)
      .toEqual([
        expect.objectContaining({
          billingPlan: 'tier-1',
          currency: 'EUR',
        }),
      ])
    expect(estimates.map((asked) => asked.currency)).not.toContain('USD')
  })

  test('an organization Cloud keeps in dollars is priced in dollars', async ({
    page,
  }) => {
    const { changes } = await mockAppwriteApi(page, {
      countryCode: 'FR',
      locked: true,
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    // Test for FAILURE: euros never show, not even while Cloud is asked.
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await expect(page.getByText('€', { exact: false })).toHaveCount(0)
    await proCta(page).click()
    await page
      .getByRole('button', { name: 'Upgrade to Pro · Pay $25.00' })
      .click()
    await expect(page.getByText('Currency Org is on Pro')).toBeVisible()
    expect(changes).toEqual([expect.objectContaining({ currency: 'USD' })])
  })

  test('an organization already in euros keeps them abroad', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      countryCode: 'US',
      organizationCurrency: 'EUR',
      locked: true,
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await expect(page.getByText('€23', { exact: true })).toBeVisible()
  })

  test('a coupon moves a UK checkout to dollars, and removing it back', async ({
    page,
  }) => {
    const { estimates } = await mockAppwriteApi(page, { countryCode: 'GB' })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await interval(page, 'Annual').click()
    await proCta(page).click()
    await expect(
      page.getByText('Then £192.00 / year', { exact: false }),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Add coupon code' }).click()
    await page.getByPlaceholder('Coupon code').fill(COUPON)
    await page.getByRole('button', { name: 'Apply', exact: true }).click()

    const note = page.getByText(
      'This code is in US dollars, so your plan is billed in US dollars.',
    )
    await expect(note).toBeVisible()
    await expect(
      page.getByRole('button', { name: 'Upgrade to Pro · Pay $190.00' }),
    ).toBeVisible()
    // Test for FAILURE: the code is never sent with pounds, which Cloud refuses.
    expect(
      estimates.filter((asked) => asked.couponId && asked.currency !== 'USD'),
    ).toEqual([])

    await page.getByRole('button', { name: 'Remove coupon' }).click()
    await expect(note).toHaveCount(0)
    await expect(
      page.getByRole('button', { name: 'Upgrade to Pro · Pay £192.00' }),
    ).toBeVisible()
  })

  for (const path of ['/pricing', `/upgrade?orgId=${ORG_ID}`]) {
    test(`the debug menu's country decides the prices on ${path}`, async ({
      page,
    }) => {
      await mockAppwriteApi(page, { countryCode: 'US' })
      await page.goto(path)
      const price = (amount: string) =>
        page.getByText(amount, { exact: true }).first()
      const start = page.getByText('$10', { exact: true })
      await expect(price('$25')).toBeVisible()

      await page.keyboard.type('pink')
      await page.getByRole('button', { name: 'Debug menu' }).click()
      await page.getByRole('option', { name: 'Locale' }).click()
      await page.getByRole('option', { name: 'Country' }).click()
      const panel = page.getByLabel('Locale', { exact: true })
      const pick = (name: string) =>
        panel.getByRole('button', { name, exact: false }).click()

      // Test for SUCCESS: every price follows, without a reload.
      await pick('United Kingdom')
      await expect(price('£20')).toBeVisible()
      await expect(price('$25')).toHaveCount(0)
      await pick('Germany')
      await expect(price('€23')).toBeVisible()
      await pick('India')
      await expect(price('$25')).toBeVisible()
      await expect(start.first()).toBeVisible()
      await pick('Auto')
      await expect(start).toHaveCount(0)

      // Test for SUCCESS: and it holds after one.
      await pick('United Kingdom')
      await page.reload()
      await expect(price('£20')).toBeVisible()
      // Test for FAILURE: the panel never leaves the window.
      const box = await page.getByLabel('Locale', { exact: true }).boundingBox()
      expect(box!.x).toBeGreaterThanOrEqual(0)
      expect(box!.x + box!.width).toBeLessThanOrEqual(
        page.viewportSize()!.width,
      )
    })
  }
})

import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Annual Pro (mocked API). Cloud sells it as a plan of its own, off the plan
 * list and priced for the year; people see one Pro card, priced by the month,
 * with a toggle. These follow the plan each choice sends to the API.
 */

const ORG_ID = 'org-annual'
const CARD_ID = 'card-visa'
const TERM_END = '2027-12-27T00:00:00.000+00:00'

const FREE = { $id: 'tier-0', name: 'Free', order: 0, price: 0 }
const PRO = { $id: 'tier-1', name: 'Pro', order: 10, price: 25 }
const PRO_ANNUAL = {
  $id: 'tier-1-annual',
  name: 'Pro (annual)',
  order: 10,
  price: 240,
}
const SCALE = { $id: 'tier-2', name: 'Scale', order: 20, price: 599 }
const PLANS = [FREE, PRO, PRO_ANNUAL, SCALE].map((plan) => ({
  ...plan,
  desc: `The ${plan.name} plan`,
  selfService: true,
}))

const CARD = {
  $id: CARD_ID,
  providerMethodId: 'pm_visa',
  last4: '4242',
  brand: 'visa',
  expiryMonth: 12,
  expiryYear: 2030,
  name: 'Ola Owner',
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

/** What Cloud quotes for moving to `planId`. */
function estimate(currentPlan: string, planId: string) {
  const annual = planId === PRO_ANNUAL.$id
  const plan = annual ? PRO_ANNUAL : PRO
  const discount =
    currentPlan === PRO.$id
      ? { label: 'Unused Pro plan balance', value: 12.5 }
      : currentPlan === PRO_ANNUAL.$id
        ? { label: 'Unused Pro (annual) plan balance', value: 200 }
        : null
  return {
    currency: 'USD',
    amount: plan.price,
    grossAmount: Math.max(plan.price - (discount?.value ?? 0), 0),
    credits: 0,
    items: [{ label: `${plan.name} plan`, value: plan.price }],
    discounts: discount ? [discount] : [],
    recurringCharge: plan.price,
    recurringInterval: annual ? 'P1Y' : 'P30D',
    termStartDate: annual ? '2026-12-27T00:00:00.000+00:00' : null,
    termEndDate: annual ? TERM_END : null,
  }
}

/** Returns the plan of every plan change sent to the API. */
async function mockAppwriteApi(
  page: Page,
  { currentPlan = FREE.$id, sellsAnnual = true } = {},
): Promise<string[]> {
  let plan = currentPlan
  const changes: string[] = []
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
    const organization = () => ({
      $id: ORG_ID,
      name: 'Annual Org',
      billingPlan: plan,
      billingPlanId: plan,
      paymentMethodId: CARD_ID,
      billingTermEndDate: plan === PRO_ANNUAL.$id ? TERM_END : null,
    })
    const body = () =>
      JSON.parse(request.postData() ?? '{}') as { billingPlan?: string }

    if (path === `/organizations/${ORG_ID}/plan/estimations`) {
      return json(200, estimate(plan, body().billingPlan ?? ''))
    }
    if (method === 'PATCH' && path === `/organizations/${ORG_ID}/plan`) {
      plan = body().billingPlan ?? plan
      changes.push(plan)
      return json(200, organization())
    }
    if (path === `/organizations/${ORG_ID}/validate`) {
      return json(200, organization())
    }
    if (method !== 'GET') return json(404, { code: 404, message: 'Not found' })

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
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [organization()] })
    }
    if (path === `/organizations/${ORG_ID}`) return json(200, organization())
    if (path === `/organizations/${ORG_ID}/plan`) {
      return json(
        200,
        PLANS.find((item) => item.$id === plan),
      )
    }
    // As in production: the list leaves annual out, and it is read by id.
    if (path === '/console/plans') {
      const plans = PLANS.filter((item) =>
        [FREE.$id, PRO.$id].includes(item.$id),
      )
      return json(200, { total: plans.length, plans })
    }
    if (path === `/console/plans/${PRO_ANNUAL.$id}` && sellsAnnual) {
      return json(
        200,
        PLANS.find((item) => item.$id === PRO_ANNUAL.$id),
      )
    }
    if (path === '/organization/projects') {
      return json(200, { total: 0, projects: [] })
    }
    return json(404, { code: 404, message: 'Not found' })
  })
  return changes
}

const proCta = (page: Page) =>
  page.locator('[data-analytics="upgrade-select-pro"]')
const interval = (page: Page, name: 'Annual' | 'Monthly') =>
  page
    .getByRole('radiogroup', { name: 'Billing interval' })
    .getByRole('radio', { name })

test.describe('annual plans', () => {
  test('the pricing page shows annual by the month, and monthly on the toggle', async ({
    page,
  }) => {
    await page.goto('/pricing')
    const annual = interval(page, 'Annual')

    // Test for SUCCESS: annual first, by the month, saying what is billed.
    await expect(annual).toBeChecked()
    await expect(annual).toContainText('Save 20%')
    // The hero card and the closing card.
    await expect(page.getByText('$20', { exact: true })).toHaveCount(2)
    await expect(page.getByText('$240 billed annually')).toHaveCount(2)

    // Test for SUCCESS: both follow the toggle.
    await expect(async () => {
      await interval(page, 'Monthly').click()
      await expect(page.getByText('$25', { exact: true })).toHaveCount(2, {
        timeout: 1_000,
      })
    }).toPass()
    await expect(page.getByText('$240 billed annually')).toHaveCount(0)
  })

  test('a Free organization upgrades to annual Pro by default', async ({
    page,
  }) => {
    const changes = await mockAppwriteApi(page)
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    // Test for SUCCESS: one Pro card, at either price.
    await expect(interval(page, 'Annual')).toBeChecked()
    await expect(interval(page, 'Annual')).toContainText('Save 20%')
    await expect(proCta(page)).toHaveCount(1)
    await expect(page.getByText('$20', { exact: true })).toBeVisible()
    await expect(page.getByText('$240 billed annually')).toBeVisible()
    await interval(page, 'Monthly').click()
    await expect(proCta(page)).toHaveCount(1)
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await interval(page, 'Annual').click()

    // Test for SUCCESS: the checkout states the year, and can still change it.
    await proCta(page).click()
    await page.waitForURL(/plan=tier-1-annual/)
    await expect(
      page.getByText('Then $240.00 / year', { exact: false }),
    ).toBeVisible()
    await interval(page, 'Monthly').click()
    await page.waitForURL(/plan=tier-1(&|$)/)
    await expect(
      page.getByText('Then $25.00 / month', { exact: false }),
    ).toBeVisible()
    await interval(page, 'Annual').click()
    await page.waitForURL(/plan=tier-1-annual/)

    await page
      .getByRole('button', { name: 'Upgrade to Pro · Pay $240.00' })
      .click()
    await expect(page.getByText('Annual Org is on Pro')).toBeVisible()
    await expect(
      page.getByText('Paid for the year, until', { exact: false }),
    ).toBeVisible()
    expect(changes).toEqual([PRO_ANNUAL.$id])
  })

  test('a monthly Pro organization switches to annual', async ({ page }) => {
    const changes = await mockAppwriteApi(page, { currentPlan: PRO.$id })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    // Test for SUCCESS: still its current plan, offered the other way.
    await expect(proCta(page)).toHaveText('Switch to annual')
    await proCta(page).click()
    await expect(page.getByText('Unused Pro plan balance')).toBeVisible()
    await page
      .getByRole('button', { name: 'Switch to annual · Pay $227.50' })
      .click()
    await expect(page.getByText('Annual Org is on Pro')).toBeVisible()
    expect(changes).toEqual([PRO_ANNUAL.$id])
  })

  test('an annual organization goes back to monthly, which is no downgrade', async ({
    page,
  }) => {
    const changes = await mockAppwriteApi(page, { currentPlan: PRO_ANNUAL.$id })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await interval(page, 'Monthly').click()
    await expect(proCta(page)).toHaveText('Switch to monthly')
    await proCta(page).click()

    await expect(
      page.getByRole('heading', { name: 'Switch to monthly billing' }),
    ).toBeVisible()
    await expect(
      page.getByText('What happens to your annual payment'),
    ).toBeVisible()
    // Test for FAILURE: nothing about downgrading or losing anything.
    await expect(page.getByText('Downgrade', { exact: false })).toHaveCount(0)

    await page.getByRole('button', { name: 'Switch to monthly' }).click()
    await expect.poll(() => changes).toEqual([PRO.$id])
  })

  test('without annual on sale, or above Pro, only monthly is offered', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { sellsAnnual: false })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await expect(interval(page, 'Annual')).toHaveCount(0)

    // Cloud refuses to start an annual term from a higher plan.
    await page.unrouteAll()
    await mockAppwriteApi(page, { currentPlan: SCALE.$id })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await expect(interval(page, 'Annual')).toHaveCount(0)
  })
})

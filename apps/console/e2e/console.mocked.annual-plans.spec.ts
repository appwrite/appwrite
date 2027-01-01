import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Annual Pro and Start (mocked API). Cloud sells each as a plan of its own, off
 * the plan list and priced for the year; people see one card per plan, priced
 * by the month, with a toggle. These follow the plan each choice sends to the
 * API.
 */

const ORG_ID = 'org-annual'
const CARD_ID = 'card-visa'
const TERM_END = '2027-12-27T00:00:00.000+00:00'
const EDUCATION_ENDED = '2026-11-01T00:00:00.000+00:00'

const FREE = { $id: 'tier-0', name: 'Free', order: 0, price: 0 }
const START = {
  $id: 'tier-1-1',
  name: 'Start',
  order: 5,
  price: 10,
  eligibleCountries: ['IN'],
}
const START_ANNUAL = {
  ...START,
  $id: 'tier-1-1-annual',
  name: 'Start (annual)',
  price: 96,
}
const PRO = { $id: 'tier-1', name: 'Pro', order: 10, price: 25 }
const PRO_ANNUAL = {
  $id: 'tier-1-annual',
  name: 'Pro (annual)',
  order: 10,
  price: 240,
}
const SCALE = { $id: 'tier-2', name: 'Scale', order: 20, price: 599 }
/** On Cloud's plan list, but not a plan the Console offers. */
const TRIAL = {
  $id: 'tier-1-with-trial',
  name: 'Pro with trial',
  order: 10,
  price: 25,
}
/** Granted by the Education program, so never on the plan list. */
const EDUCATION = { $id: 'auto-1', name: 'Education', order: 0, price: 0 }
const PLANS = [
  FREE,
  START,
  START_ANNUAL,
  PRO,
  PRO_ANNUAL,
  TRIAL,
  SCALE,
  EDUCATION,
].map((plan) => ({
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
  const plan = PLANS.find((item) => item.$id === planId) ?? PRO
  const annual = plan.$id.endsWith('-annual')
  const unused = {
    [START.$id]: 5,
    [START_ANNUAL.$id]: 80,
    [PRO.$id]: 12.5,
    [PRO_ANNUAL.$id]: 200,
  }[currentPlan]
  const discount = unused
    ? {
        label: `Unused ${PLANS.find((item) => item.$id === currentPlan)?.name} plan balance`,
        value: unused,
      }
    : null
  return {
    currency: 'USD',
    amount: plan.price,
    grossAmount: Math.max(plan.price - (discount?.value ?? 0), 0),
    discount: discount?.value ?? 0,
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
  { currentPlan = FREE.$id, sellsAnnual = true, countryCode = 'US' } = {},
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
      billingTermEndDate: plan.endsWith('-annual') ? TERM_END : null,
      educationExpiresAt: plan === EDUCATION.$id ? EDUCATION_ENDED : null,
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
    if (path === `/organizations/${ORG_ID}/roles`) {
      return json(200, {
        roles: ['owner'],
        scopes: ['billing.read', 'billing.write', 'organizations.write'],
      })
    }
    // As in production: the list leaves out annual plans, and Start outside its
    // countries. Any plan is read by id.
    if (path === '/console/plans') {
      const plans = PLANS.filter((item) =>
        [
          FREE.$id,
          PRO.$id,
          TRIAL.$id,
          ...(START.eligibleCountries.includes(countryCode) ? [START.$id] : []),
        ].includes(item.$id),
      )
      return json(200, { total: plans.length, plans })
    }
    const byId = PLANS.find((item) => path === `/console/plans/${item.$id}`)
    if (byId && (sellsAnnual || !byId.$id.endsWith('-annual'))) {
      return json(200, byId)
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
const startCta = (page: Page) =>
  page.locator('[data-analytics="upgrade-select-start"]')
const interval = (page: Page, name: 'Annual' | 'Monthly') =>
  page
    .getByRole('radiogroup', { name: 'Billing interval' })
    .getByRole('radio', { name })

test.describe('annual plans', () => {
  test('the pricing page shows monthly, and annual by the month on the toggle', async ({
    page,
  }) => {
    await page.goto('/pricing')

    // Test for SUCCESS: monthly first, saying what a year would save.
    await expect(interval(page, 'Monthly')).toBeChecked()
    await expect(
      page
        .getByRole('radiogroup', { name: 'Billing interval' })
        .getByRole('radio'),
    ).toHaveText(['Monthly', /^Annual/])
    await expect(interval(page, 'Annual')).toContainText('Save 20%')
    // The hero card and the closing card.
    await expect(page.getByText('$25', { exact: true })).toHaveCount(2)
    await expect(page.getByText('billed annually')).toHaveCount(0)

    // Test for SUCCESS: both follow the toggle, saying what is billed.
    await expect(async () => {
      await interval(page, 'Annual').click()
      await expect(page.getByText('$20', { exact: true })).toHaveCount(2, {
        timeout: 1_000,
      })
    }).toPass()
    await expect(page.getByText('$240 billed annually')).toHaveCount(2)
  })

  test('a Free organization upgrades to monthly Pro by default', async ({
    page,
  }) => {
    const changes = await mockAppwriteApi(page)
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await expect(interval(page, 'Monthly')).toBeChecked()
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await proCta(page).click()
    await page.waitForURL(/plan=tier-1(&|$)/)
    await expect(
      page.getByText('Then $25.00 / month', { exact: false }),
    ).toBeVisible()
    await page
      .getByRole('button', { name: 'Upgrade to Pro · Pay $25.00' })
      .click()
    await expect(page.getByText('Annual Org is on Pro')).toBeVisible()
    expect(changes).toEqual([PRO.$id])
  })

  test('an organization leaving Education picks monthly Pro by default', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { currentPlan: EDUCATION.$id })
    await page.goto(`/organizations/${ORG_ID}/settings/billing`)

    // Test for SUCCESS: the picker opens on monthly, with annual on the toggle.
    const picker = page.getByRole('dialog', {
      name: 'Congratulations on graduating from the Appwrite Education program!',
    })
    await expect(interval(page, 'Monthly')).toBeChecked()
    await expect(interval(page, 'Annual')).toContainText('Save 20%')
    await expect(picker.getByText('$25', { exact: true })).toBeVisible()
    await expect(picker.getByText('billed annually')).toHaveCount(0)

    // Test for SUCCESS: the checkout asks for the month.
    await proCta(page).click()
    await picker.getByRole('button', { name: 'Continue' }).click()
    await page.waitForURL(/plan=tier-1(&|$)/)
    await expect(
      page.getByText('Then $25.00 / month', { exact: false }),
    ).toBeVisible()
  })

  test('a Free organization upgrades to annual Pro', async ({ page }) => {
    const changes = await mockAppwriteApi(page)
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    // Test for SUCCESS: one Pro card, at either price.
    await expect(interval(page, 'Annual')).toContainText('Save 20%')
    await expect(proCta(page)).toHaveCount(1)
    await expect(page.getByText('$25', { exact: true })).toBeVisible()
    await interval(page, 'Annual').click()
    await expect(proCta(page)).toHaveCount(1)
    await expect(page.getByText('$20', { exact: true })).toBeVisible()
    // The year's total waits for the checkout's pay button.
    await expect(
      page.getByText('Billed annually', { exact: true }),
    ).toHaveCount(1)
    await expect(page.getByText('$240')).toHaveCount(0)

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

  test('a plan Cloud lists stays hidden until the Console offers it', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await expect(proCta(page)).toHaveCount(1)
    await expect(page.getByText(TRIAL.name)).toHaveCount(0)
  })

  test('an organization on a plan the Console does not offer still sees it', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { currentPlan: TRIAL.$id })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    const current = page.getByRole('region', { name: TRIAL.name })
    await expect(
      current.getByRole('button', { name: 'Current plan' }),
    ).toBeVisible()
    await expect(proCta(page)).toHaveCount(1)
  })

  test('a monthly Pro organization switches to annual', async ({ page }) => {
    const changes = await mockAppwriteApi(page, { currentPlan: PRO.$id })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    // Test for SUCCESS: its current plan, offered the other way.
    await expect(proCta(page)).toHaveText('Current plan')
    await interval(page, 'Annual').click()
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

    // Test for SUCCESS: it opens on the price the organization pays.
    await expect(interval(page, 'Annual')).toBeChecked()
    await expect(proCta(page)).toHaveText('Current plan')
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

  test('where Start is sold, the pricing page shows it by the year too', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { countryCode: 'IN' })
    await page.goto('/pricing')

    // Test for SUCCESS: the hero card and the closing card, one saving for all.
    await expect(page.getByText('$10', { exact: true })).toHaveCount(2)
    await expect(page.getByText('billed annually')).toHaveCount(0)
    await expect(interval(page, 'Annual')).toContainText('Save 20%')
    await interval(page, 'Annual').click()
    await expect(page.getByText('$8', { exact: true })).toHaveCount(2)
    await expect(page.getByText('$96 billed annually')).toHaveCount(2)
    await expect(page.getByText('$240 billed annually')).toHaveCount(2)
  })

  test('a Free organization upgrades to annual Start', async ({ page }) => {
    const changes = await mockAppwriteApi(page, { countryCode: 'IN' })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await expect(startCta(page)).toHaveCount(1)
    await interval(page, 'Annual').click()
    await expect(startCta(page)).toHaveCount(1)
    await expect(page.getByText('$8', { exact: true })).toBeVisible()
    await expect(page.getByText('$96')).toHaveCount(0)
    await startCta(page).click()
    await page.waitForURL(/plan=tier-1-1-annual/)
    await expect(
      page.getByText('Then $96.00 / year', { exact: false }),
    ).toBeVisible()
    await interval(page, 'Monthly').click()
    await page.waitForURL(/plan=tier-1-1(&|$)/)
    await interval(page, 'Annual').click()
    await page.waitForURL(/plan=tier-1-1-annual/)

    await page
      .getByRole('button', { name: 'Upgrade to Start · Pay $96.00' })
      .click()
    await expect(page.getByText('Annual Org is on Start')).toBeVisible()
    expect(changes).toEqual([START_ANNUAL.$id])
  })

  test('a monthly Start organization switches to annual', async ({ page }) => {
    const changes = await mockAppwriteApi(page, {
      currentPlan: START.$id,
      countryCode: 'IN',
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await interval(page, 'Annual').click()
    await expect(startCta(page)).toHaveText('Switch to annual')
    await startCta(page).click()
    await page
      .getByRole('button', { name: 'Switch to annual · Pay $91.00' })
      .click()
    await expect(page.getByText('Annual Org is on Start')).toBeVisible()
    expect(changes).toEqual([START_ANNUAL.$id])
  })

  test('an annual Start organization upgrades to annual Pro', async ({
    page,
  }) => {
    const changes = await mockAppwriteApi(page, {
      currentPlan: START_ANNUAL.$id,
      countryCode: 'IN',
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)

    await proCta(page).click()
    await page.waitForURL(/plan=tier-1-annual/)
    await expect(
      page.getByText('Unused Start (annual) plan balance'),
    ).toBeVisible()
    // Cloud sends the balance as a line and as the total: it is one discount.
    await expect(page.getByText('-$80.00', { exact: true })).toHaveCount(1)
    await expect(page.getByText('Discount', { exact: true })).toHaveCount(0)
    await page
      .getByRole('button', { name: 'Upgrade to Pro · Pay $160.00' })
      .click()
    await expect(page.getByText('Annual Org is on Pro')).toBeVisible()
    expect(changes).toEqual([PRO_ANNUAL.$id])
  })

  test('a Start organization can change how it pays from any country', async ({
    page,
  }) => {
    // Test for SUCCESS: monthly to annual, offered on the billing page.
    let changes = await mockAppwriteApi(page, {
      currentPlan: START.$id,
      countryCode: 'US',
    })
    await page.goto(`/organizations/${ORG_ID}/settings/billing`)
    await page.getByRole('link', { name: 'Pay annually and save 20%' }).click()
    await page.waitForURL(/plan=tier-1-1-annual/)
    await page
      .getByRole('button', { name: 'Switch to annual · Pay $91.00' })
      .click()
    await expect(page.getByText('Annual Org is on Start')).toBeVisible()
    expect(changes).toEqual([START_ANNUAL.$id])

    // And back to monthly.
    await page.unrouteAll()
    changes = await mockAppwriteApi(page, {
      currentPlan: START_ANNUAL.$id,
      countryCode: 'US',
    })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await interval(page, 'Monthly').click()
    await expect(startCta(page)).toHaveText('Switch to monthly')
    await startCta(page).click()
    await page.getByRole('button', { name: 'Switch to monthly' }).click()
    await expect.poll(() => changes).toEqual([START.$id])

    // Test for FAILURE: nobody else is offered Start there.
    await page.unrouteAll()
    await mockAppwriteApi(page, { countryCode: 'US' })
    await page.goto(`/upgrade?orgId=${ORG_ID}`)
    await expect(proCta(page)).toBeVisible()
    await expect(startCta(page)).toHaveCount(0)
  })

  test('from Pro, Start is only offered by the month', async ({ page }) => {
    for (const currentPlan of [PRO.$id, PRO_ANNUAL.$id]) {
      await page.unrouteAll()
      await mockAppwriteApi(page, { currentPlan, countryCode: 'IN' })
      await page.goto(`/upgrade?orgId=${ORG_ID}`)

      // Test for FAILURE: Cloud refuses annual Start from a higher plan.
      await expect(page.getByText('$10', { exact: true })).toBeVisible()
      await expect(page.getByText('$96', { exact: false })).toHaveCount(0)
      await startCta(page).click()
      await page.waitForURL(/plan=tier-1-1(&|$)/)
    }
  })
})

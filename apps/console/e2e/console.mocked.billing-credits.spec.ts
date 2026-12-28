import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { CONSOLE_SESSION_COOKIE_NAME } from '../src/lib/console-session-cookie'

const ORGANIZATION_ID = 'freeorganization0001'

/** Onboarding rewards, as Cloud grants them into a Free organization. */
const REWARDS = ['github', 'discord', 'x', 'linkedin', 'youtube'].map(
  (reward) => ({
    $id: `credit-${reward}`,
    $createdAt: new Date().toISOString(),
    couponId: `onboarding-${reward}`,
    credits: 2,
    total: 2,
    expiration: new Date(Date.now() + 180 * 24 * 60 * 60 * 1000).toISOString(),
    status: 'active',
  }),
)

/** The billing page of a Free organization that holds `credits`. */
async function openBilling(page: Page, credits: object[]) {
  const baseURL = String(test.info().project.use.baseURL)
  await page.addInitScript(() => {
    localStorage.setItem('screenshot:modeOpen', 'false')
    localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud' }),
    )
  })
  await page.context().addCookies([
    {
      name: CONSOLE_SESSION_COOKIE_NAME,
      value: 'mock-session',
      url: baseURL,
    },
  ])

  const origin = new URL(baseURL).origin
  const createdAt = new Date().toISOString()
  const organization = {
    $id: ORGANIZATION_ID,
    $createdAt: createdAt,
    $updatedAt: createdAt,
    prefs: {},
    status: 'active',
    billingPlanId: 'tier-0',
    name: 'Personal Projects',
    total: 1,
    billingPlan: 'tier-0',
  }
  const responses: Record<string, unknown> = {
    '/account': {
      $id: 'owner',
      $createdAt: createdAt,
      $updatedAt: createdAt,
      name: 'Ada Lovelace',
      email: 'ada@example.com',
      registration: createdAt,
      status: true,
      labels: [],
      passwordUpdate: createdAt,
      phone: '',
      emailVerification: true,
      phoneVerification: false,
      mfa: false,
      prefs: { organization: ORGANIZATION_ID },
      targets: [],
      accessedAt: createdAt,
    },
    '/account/prefs': {},
    '/account/sessions': { total: 0, sessions: [] },
    '/account/payment-methods': { total: 0, paymentMethods: [] },
    '/account/billing-addresses': { total: 0, billingAddresses: [] },
    '/health/version': { version: '1.9.0' },
    '/locale': { countryCode: 'US', eu: false },
    '/teams': { total: 1, teams: [organization] },
    '/organizations': { total: 1, teams: [organization] },
    [`/teams/${ORGANIZATION_ID}`]: organization,
    [`/organizations/${ORGANIZATION_ID}`]: organization,
    [`/organizations/${ORGANIZATION_ID}/plan`]: {
      $id: 'tier-0',
      name: 'Free',
      price: 0,
      selfService: true,
      supportsCredits: false,
    },
    [`/organizations/${ORGANIZATION_ID}/credits`]: {
      total: credits.length,
      credits,
    },
    [`/organizations/${ORGANIZATION_ID}/invoices`]: {
      total: 0,
      invoices: [],
    },
  }

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const path = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === origin && !path) return route.continue()

    const headers = {
      'access-control-allow-origin': request.headers().origin ?? '*',
      'access-control-allow-credentials': 'true',
      'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
      'access-control-allow-headers':
        request.headers()['access-control-request-headers'] ?? '*',
    }
    if (!path || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    // Saving prefs answers with the whole account.
    if (path === '/account/prefs' && request.method() === 'PATCH') {
      responses['/account'] = {
        ...(responses['/account'] as object),
        prefs: request.postDataJSON().prefs ?? {},
      }
      responses['/account/prefs'] = request.postDataJSON().prefs ?? {}
      return route.fulfill({
        status: 200,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(responses['/account']),
      })
    }
    const found = path in responses
    return route.fulfill({
      status: found ? 200 : 404,
      headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify(
        found
          ? responses[path]
          : {
              code: 404,
              type: 'general_route_not_found',
              message: 'Not found',
            },
      ),
    })
  })

  await page.goto(`/organizations/${ORGANIZATION_ID}/settings/billing`)
  return page
    .locator('div.rounded-xl')
    .filter({ has: page.getByRole('heading', { name: 'Available credits' }) })
    .last()
}

test('a Free organization sees the credits it holds', async ({ page }) => {
  const section = await openBilling(page, REWARDS)

  await expect(
    section.getByText(
      'These credits apply when you upgrade to a paid plan. Each expires on the date shown.',
    ),
  ).toBeVisible()
  await expect(section.getByText('Balance: $10.00')).toBeVisible()
  await expect(section.getByText('onboarding-github')).toBeVisible()
  // Free cannot redeem codes, so it is asked to upgrade instead.
  await expect(section.getByText('Upgrade to add credits.')).toBeVisible()
  await expect(
    section.getByRole('button', { name: 'Add credits' }),
  ).toHaveCount(0)
})

test('a Free organization without credits is asked to upgrade', async ({
  page,
}) => {
  const section = await openBilling(page, [])

  await expect(section.getByText('Upgrade to add credits.')).toBeVisible()
  await expect(section.getByText('Available balance')).toHaveCount(0)
})

import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Payment history rows for invoices the bank has not settled, or settled and
 * then reversed (mocked API).
 *
 * A processing invoice is a charge the bank holds before settling it, such as
 * the 26 hour pre-debit notice on Indian cards. It can keep the organization
 * read-only, so the owner must see it, and paying again would not help, so the
 * row explains the wait instead of offering a retry. Refunded and disputed
 * invoices are part of the organization's billing history.
 */

const ORG_ID = 'org-statuses'

const ACCOUNT = {
  $id: 'user-owner',
  name: 'Ola Owner',
  email: 'ola.owner@example.com',
}

const CARD = {
  $id: 'card-default',
  providerMethodId: 'pm_default',
  brand: 'visa',
  last4: '4242',
  expiryMonth: 12,
  expiryYear: 2030,
  expired: false,
  failed: false,
  userId: ACCOUNT.$id,
}

const ORGANIZATION = {
  $id: ORG_ID,
  name: 'Statuses Org',
  billingPlan: 'tier-1',
  paymentMethodId: CARD.$id,
  backupPaymentMethodId: '',
}

function invoice(id: string, status: string, dueAt: string) {
  return {
    $id: id,
    $createdAt: dueAt,
    $updatedAt: dueAt,
    teamId: ORG_ID,
    aggregationId: `aggregation-${id}`,
    amount: 25,
    grossAmount: 25,
    currency: 'USD',
    dueAt,
    status,
    clientSecret: '',
    lastError: '',
  }
}

const INVOICES = [
  invoice('invoice-processing', 'processing', '2026-11-08T00:00:00.000+00:00'),
  invoice('invoice-disputed', 'disputed', '2026-10-08T00:00:00.000+00:00'),
  invoice('invoice-refunded', 'refunded', '2026-09-08T00:00:00.000+00:00'),
  invoice('invoice-failed', 'failed', '2026-08-08T00:00:00.000+00:00'),
]

const NOT_FOUND = {
  message: 'Not found',
  code: 404,
  type: 'general_route_not_found',
  version: '1.0',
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
    'access-control-expose-headers': 'x-appwrite-session',
  }
}

async function mockApis(page: Page) {
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const headers = corsHeaders(route)

    if (request.method() === 'OPTIONS') {
      await route.fulfill({ status: 204, headers })
      return
    }

    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (request.method() !== 'GET') return json(404, NOT_FOUND)

    const path = appwriteApiPath(request.url())
    const now = new Date().toISOString()

    if (path === '/account') {
      return json(200, {
        ...ACCOUNT,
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
      })
    }
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (path === '/account/payment-methods') {
      return json(200, { total: 1, paymentMethods: [CARD] })
    }
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [ORGANIZATION] })
    }
    if (path === `/organizations/${ORG_ID}`) return json(200, ORGANIZATION)
    if (path === `/organizations/${ORG_ID}/invoices`) {
      return json(200, { total: INVOICES.length, invoices: INVOICES })
    }
    if (path === `/organizations/${ORG_ID}/payment-methods/${CARD.$id}`) {
      return json(200, CARD)
    }

    return json(404, NOT_FOUND)
  })
}

test.describe('invoice statuses in payment history (mocked API)', () => {
  test('processing, disputed and refunded invoices show, and only failed ones offer a retry', async ({
    page,
  }) => {
    await mockApis(page)
    await page.goto(
      `/organizations/${ORG_ID}/settings/billing#payment-history`,
      { waitUntil: 'domcontentloaded' },
    )

    const history = page.locator('#payment-history')
    const rows = history.locator('tbody tr')
    await expect(rows).toHaveCount(INVOICES.length, { timeout: 30_000 })

    const processing = rows.filter({ hasText: 'Processing' })
    await expect(processing).toHaveCount(1)
    await expect(processing.getByRole('button', { name: /^Retry/ })).toHaveCount(
      0,
    )
    await processing.getByLabel('About processing payments').focus()
    await expect(page.getByRole('tooltip')).toContainText(
      'Your bank is still processing this payment.',
    )

    await expect(rows.filter({ hasText: 'Disputed' })).toHaveCount(1)
    await expect(rows.filter({ hasText: 'Refunded' })).toHaveCount(1)
    await expect(history.getByRole('button', { name: /^Retry/ })).toHaveCount(1)
    await expect(
      rows.filter({ hasText: 'Failed' }).getByRole('button', { name: /^Retry/ }),
    ).toHaveCount(1)
  })
})

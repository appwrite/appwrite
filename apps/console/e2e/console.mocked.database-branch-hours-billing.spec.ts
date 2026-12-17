import type { Locator, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'
import { CONSOLE_SESSION_COOKIE_NAME } from '../src/lib/console-session-cookie'

/**
 * Database branch hours on the billing page. On an organization-level plan
 * the allowance is shared across the organization, so only the organization
 * row compares usage with it; each project row shows that project's hours
 * alone. A plan that bills usage per project (Pro, Scale) includes the
 * allowance per project and compares every project with it. Cloud records
 * the usage in seconds and the plan allowance in hours. An organization-level
 * plan reads usage from the aggregation; a per-project plan reads it from the
 * invoice's per-project items.
 */

const orgId = 'branch-hours'
const invoiceId = 'current-invoice'
const aggregationId = 'branch-hours-aggregation'

const SECONDS_PER_HOUR = 3_600

const PERIOD = {
  from: '2026-11-01T00:00:00.000+00:00',
  to: '2026-12-01T00:00:00.000+00:00',
}

const branchHoursItem = {
  type: 'usage',
  description: 'Database branch hours',
  resourceId: 'databaseBranchHours',
  ...PERIOD,
}

function invoice(usagePerProject: boolean) {
  return {
    $id: invoiceId,
    $updatedAt: '2026-11-20T00:00:00.000+00:00',
    grossAmount: usagePerProject ? 0 : 8,
    creditsUsed: 0,
    currency: 'USD',
    status: 'pending',
    dueAt: PERIOD.to,
    items: usagePerProject
      ? [
          {
            ...branchHoursItem,
            projectId: 'project-a',
            amount: 0,
            quantity: 400 * SECONDS_PER_HOUR,
          },
          {
            ...branchHoursItem,
            projectId: 'project-b',
            amount: 0,
            quantity: 500 * SECONDS_PER_HOUR,
          },
        ]
      : [
          {
            ...branchHoursItem,
            amount: 800,
            quantity: 900 * SECONDS_PER_HOUR,
          },
        ],
  }
}

const projects = [
  { $id: 'project-a', name: 'Checkout', teamId: orgId },
  { $id: 'project-b', name: 'Search', teamId: orgId },
]

const aggregation = {
  $id: aggregationId,
  $updatedAt: '2026-11-20T00:00:00.000+00:00',
  amount: 8,
  resources: [
    {
      resourceId: 'databaseBranchHours',
      value: 900 * SECONDS_PER_HOUR,
      amount: 8,
    },
  ],
  breakdown: [
    {
      $id: 'project-a',
      name: 'Checkout',
      amount: 0,
      resources: [
        {
          resourceId: 'databaseBranchHours',
          value: 400 * SECONDS_PER_HOUR,
          amount: 0,
        },
      ],
    },
    {
      $id: 'project-b',
      name: 'Search',
      amount: 0,
      resources: [
        {
          resourceId: 'databaseBranchHours',
          value: 500 * SECONDS_PER_HOUR,
          amount: 0,
        },
      ],
    },
  ],
}

function plan(usagePerProject: boolean) {
  return {
    $id: 'tier-1',
    name: 'Pro',
    price: 25,
    selfService: true,
    usagePerProject,
    databaseBranchHours: 500,
    usage: {
      databaseBranchHours: {
        name: 'Database branch hours',
        unit: 'hour',
        currency: 'USD',
        price: 0.02,
        value: 1,
        invoiceDesc:
          'Hours database branches ran, beyond the hours your plan includes.',
      },
    },
  }
}

async function mockBilling(page: Page, usagePerProject: boolean) {
  await page.context().addCookies([
    {
      name: CONSOLE_SESSION_COOKIE_NAME,
      value: 'mock-session',
      url: 'http://localhost:4173',
    },
  ])
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const headers = {
      'access-control-allow-origin':
        request.headers().origin ?? 'http://localhost:4173',
      'access-control-allow-credentials': 'true',
      'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
      'access-control-allow-headers':
        request.headers()['access-control-request-headers'] ?? '*',
    }
    if (request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const path = appwriteApiPath(request.url())
    const organization = {
      $id: orgId,
      name: 'Branch hours org',
      billingPlan: 'tier-1',
      billingInvoiceId: invoiceId,
      billingAggregationId: aggregationId,
    }
    const account = {
      $id: 'owner',
      name: 'Owner',
      email: 'owner@example.com',
      emailVerification: true,
      status: true,
      $createdAt: '2026-01-01T00:00:00.000+00:00',
      prefs: {},
      labels: [],
      targets: [],
    }
    const responses: Record<string, unknown> = {
      '/account': account,
      '/account/prefs':
        request.method() === 'PATCH'
          ? { ...account, prefs: request.postDataJSON().prefs }
          : {},
      '/health/version': { version: '1.9.0' },
      '/locale': { countryCode: 'US', eu: false },
      '/console/variables': {},
      '/organization/projects': usagePerProject
        ? { total: projects.length, projects }
        : { total: 0, projects: [] },
      '/account/billing-addresses': { total: 0, billingAddresses: [] },
      [`/organizations/${orgId}/credits`]: { total: 0, credits: [] },
      [`/teams/${orgId}`]: organization,
      '/teams': { total: 1, teams: [organization] },
      '/account/sessions': { total: 0, sessions: [] },
      '/account/payment-methods': { total: 0, paymentMethods: [] },
      '/organizations': { total: 1, teams: [organization] },
      [`/organizations/${orgId}`]: organization,
      [`/organizations/${orgId}/plan`]: plan(usagePerProject),
      [`/organizations/${orgId}/aggregations/${aggregationId}`]: aggregation,
      [`/organizations/${orgId}/invoices`]: { total: 0, invoices: [] },
      [`/organizations/${orgId}/invoices/${invoiceId}`]:
        invoice(usagePerProject),
    }
    const found = path in responses
    return route.fulfill({
      status: found ? 200 : 404,
      headers,
      contentType: 'application/json',
      body: JSON.stringify(
        found ? responses[path] : { message: 'Not found', code: 404 },
      ),
    })
  })
  await page.goto(`/organizations/${orgId}/settings/billing`)
  await expect(page.locator('[aria-label="Loading"]')).toBeHidden({
    timeout: 30_000,
  })
  return page.locator('#current-cycle-usage')
}

async function openProject(summary: Locator, name: string) {
  const button = summary.getByRole('button', { name })
  await button.click()
  await expect(button).toHaveAttribute('aria-expanded', 'true')
  return button.locator('..')
}

function branchHoursRow(scope: Locator) {
  return scope.getByText('Database branch hours', { exact: true }).locator('..')
}

test('compares only the organization total with an allowance shared across the organization', async ({
  page,
}) => {
  const summary = await mockBilling(page, false)

  const organizationRow = branchHoursRow(
    summary.getByText('Organization usage').locator('..'),
  )
  await expect(organizationRow).toContainText('900 / 500')
  await organizationRow.getByText('900 / 500').hover()
  await expect(page.getByRole('tooltip')).toContainText(
    'Your plan includes 500 hours across the organization, then $0.02 per hour. 400 hours beyond the allowance, estimated at $8.00.',
  )

  const checkout = await openProject(summary, 'Checkout')
  const checkoutRow = branchHoursRow(checkout)
  await expect(checkoutRow).toContainText('400')
  await expect(checkoutRow).not.toContainText('/ 500')
  await expect(checkoutRow.getByRole('progressbar')).toHaveCount(0)
  await checkoutRow.getByText('400', { exact: true }).hover()
  await expect(page.getByRole('tooltip')).toContainText(
    'The plan allowance applies to the whole organization.',
  )
  await expect(page.getByRole('tooltip')).not.toContainText(
    'beyond the allowance',
  )
})

test('compares each project with a per-project allowance', async ({ page }) => {
  const summary = await mockBilling(page, true)

  await expect(summary.getByText('Organization usage')).toHaveCount(0)

  const checkout = await openProject(summary, 'Checkout')
  const checkoutRow = branchHoursRow(checkout)
  await expect(checkoutRow).toContainText('400 / 500')
  await checkoutRow.getByText('400 / 500').hover()
  await expect(page.getByRole('tooltip')).toContainText(
    'Your plan includes 500 hours per project, then $0.02 per hour.',
  )
  await expect(page.getByRole('tooltip')).not.toContainText(
    'across the organization',
  )
  await expect(page.getByRole('tooltip')).not.toContainText(
    'beyond the allowance',
  )

  const search = await openProject(summary, 'Search')
  await expect(branchHoursRow(search)).toContainText('500 / 500')
})

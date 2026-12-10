import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'
import { CONSOLE_SESSION_COOKIE_NAME } from '../src/lib/console-session-cookie'

const orgId = 'recorded-lines'
const invoiceId = 'current-invoice'
const invoice = {
  $id: invoiceId,
  $updatedAt: '2026-11-01T00:00:00.000+00:00',
  grossAmount: 0,
  creditsUsed: 0,
  currency: 'USD',
  status: 'pending',
  dueAt: '2026-12-01T00:00:00.000+00:00',
  items: [
    {
      type: 'plan',
      description: 'Historical plan price',
      amount: 2500,
      from: '2026-11-01T00:00:00.000+00:00',
      to: '2026-12-01T00:00:00.000+00:00',
    },
    {
      type: 'usage',
      description: 'Recorded project bandwidth',
      amount: 1001,
      projectId: 'project-a',
      resourceId: 'bandwidth',
      quantity: 1500000000,
      from: '2026-10-01T00:00:00.000+00:00',
      to: '2026-11-01T00:00:00.000+00:00',
    },
    { type: 'discount', description: 'Usage budget cap', amount: -1000 },
    { type: 'rounding', description: 'Recorded rounding', amount: -1 },
    { type: 'credit', description: 'Trial offset', amount: -2500 },
  ],
}

// Names only: usage and prices come from the invoice's lines.
const projects = [
  { $id: 'project-a', name: 'Production API', teamId: orgId },
  {
    $id: 'project-a-staging',
    name: 'Staging',
    teamId: orgId,
    parentId: 'project-a',
  },
]

/** A list request's `limit` or `offset` query, as the SDK sends it. */
function pageQuery(url: string, method: string, fallback: number): number {
  for (const query of new URL(url).searchParams.getAll('queries[]')) {
    const parsed = JSON.parse(query) as { method?: string; values?: number[] }
    if (parsed.method === method) return Number(parsed.values?.[0] ?? fallback)
  }
  return fallback
}

async function mockBilling(
  page: Page,
  currentInvoice: unknown,
  historyInvoice?: object,
  projectList: object[] | null = projects,
  freeUsage?: object | number,
  invoicedWithoutProjectLines = false,
) {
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
    const organization = freeUsage
      ? {
          $id: orgId,
          name: 'Recorded org',
          billingPlan: invoicedWithoutProjectLines ? 'tier-1-legacy' : 'tier-0',
          billingAggregationId: 'free-aggregation',
          ...(invoicedWithoutProjectLines
            ? { billingInvoiceId: invoiceId }
            : {}),
        }
      : {
          $id: orgId,
          name: 'Recorded org',
          billingPlan: 'tier-1',
          billingInvoiceId: invoiceId,
          billingAggregationId: 'pro-aggregation',
        }
    const responses: Record<string, unknown> = {
      '/account': {
        $id: 'owner',
        name: 'Owner',
        email: 'owner@example.com',
        emailVerification: true,
        status: true,
        $createdAt: '2026-01-01T00:00:00.000+00:00',
        prefs: {},
        labels: [],
        targets: [],
      },
      '/account/prefs': {},
      '/health/version': { version: '1.9.0' },
      '/locale': { countryCode: 'US', eu: false },
      '/console/variables': {},
      '/organization/projects': projectList && {
        total: projectList.length,
        projects: projectList.slice(
          pageQuery(request.url(), 'offset', 0),
          pageQuery(request.url(), 'offset', 0) +
            pageQuery(request.url(), 'limit', projectList.length),
        ),
      },
      '/account/billing-addresses': { total: 0, billingAddresses: [] },
      [`/organizations/${orgId}/credits`]: { total: 0, credits: [] },
      [`/teams/${orgId}`]: organization,
      '/teams': { total: 1, teams: [organization] },
      '/account/sessions': { total: 0, sessions: [] },
      '/account/payment-methods': { total: 0, paymentMethods: [] },
      '/organizations': { total: 1, teams: [organization] },
      [`/organizations/${orgId}`]: organization,
      [`/organizations/${orgId}/plan`]: freeUsage
        ? {
            $id: invoicedWithoutProjectLines ? 'tier-1-legacy' : 'tier-0',
            name: invoicedWithoutProjectLines ? 'Pro (legacy)' : 'Free',
            price: invoicedWithoutProjectLines ? 15 : 0,
            selfService: true,
            usagePerProject: false,
            bandwidth: 5,
            storage: 2,
            users: 75000,
          }
        : {
            $id: 'tier-1',
            name: 'Pro',
            price: 999,
            selfService: true,
            usagePerProject: true,
            bandwidth: 1,
            storage: 2,
            users: 0, // A zero-cap resource remains visible; it is not an unset limit.
          },
      // Real Pro organizations carry an aggregation id too; serve it, so a
      // regression that reads it again is seen.
      [`/organizations/${orgId}/aggregations/pro-aggregation`]: {
        $id: 'pro-aggregation',
        amount: 6543,
        resources: [],
        breakdown: [
          {
            $id: 'project-a',
            name: 'Production API',
            amount: 888,
            resources: [{ resourceId: 'bandwidth', value: 1, amount: 777 }],
          },
        ],
      },
      [`/organizations/${orgId}/aggregations/free-aggregation`]:
        typeof freeUsage === 'object' ? freeUsage : null,
      [`/organizations/${orgId}/invoices`]: {
        total: historyInvoice ? 1 : 0,
        invoices: historyInvoice ? [historyInvoice] : [],
      },
      [`/organizations/${orgId}/invoices/${invoiceId}`]: currentInvoice,
    }
    if (path === '/account/prefs' && request.method() === 'PATCH')
      responses[path] = {
        ...(responses['/account'] as object),
        prefs: request.postDataJSON().prefs ?? {},
      }
    if (
      typeof freeUsage === 'number' &&
      path === `/organizations/${orgId}/aggregations/free-aggregation`
    ) {
      return route.fulfill({
        status: freeUsage,
        headers,
        contentType: 'application/json',
        body: JSON.stringify({
          message: 'Usage temporarily unavailable',
          code: freeUsage,
        }),
      })
    }
    const found = path in responses && responses[path] !== null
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

test('keeps project expanders and usage bars while showing only saved charges', async ({
  page,
}) => {
  const requested: string[] = []
  page.on('request', (request) =>
    requested.push(appwriteApiPath(request.url())),
  )
  const summary = await mockBilling(page, invoice)
  await expect(summary.getByText('Historical plan price')).toBeVisible()
  const projectButton = summary.getByRole('button', { name: /Production API/ })
  await expect(projectButton).toHaveAttribute('aria-expanded', 'false')
  await projectButton.click()
  await expect(projectButton).toHaveAttribute('aria-expanded', 'true')
  const project = projectButton.locator('..')
  await expect(project.getByRole('progressbar').first()).toBeVisible()
  await expect(project.getByText('1.5 GB / 1 GB')).toBeVisible()
  await expect(project.getByText('MAU', { exact: true })).toBeVisible()
  await expect(summary.getByText('Recorded project bandwidth')).toBeVisible()
  await expect(
    summary
      .getByText('Recorded project bandwidth')
      .locator('..')
      .locator('..')
      .locator('..')
      .getByText(/Oct 1, 2026/),
  ).toBeVisible()
  await expect(
    summary
      .getByText('Historical plan price')
      .locator('..')
      .locator('..')
      .getByText(/Dec 1, 2026/),
  ).toBeVisible()
  await expect(summary.getByText('Usage budget cap')).toBeVisible()
  await expect(summary.getByText('Recorded rounding')).toBeVisible()
  await expect(summary.getByText('Trial offset')).toBeVisible()
  await expect(summary.getByText('-$10.00', { exact: true })).toBeVisible()
  await expect(summary.getByText('-$0.01', { exact: true })).toBeVisible()
  await expect(
    project.getByRole('link', { name: 'Usage details' }),
  ).toHaveAttribute('href', '/projects/project-a/usage')
  await expect(summary.getByText('$0.00', { exact: true })).toBeVisible()
  await expect(summary.getByText('$999.00')).toHaveCount(0)
  await expect(summary.getByRole('button', { name: /Staging/ })).toHaveCount(0)
  expect(requested.some((path) => path.includes('/aggregations/'))).toBe(false)
  await summary.screenshot({
    path: test.info().outputPath('recorded-lines.png'),
  })
})

test('applies only recorded account credits once', async ({ page }) => {
  const summary = await mockBilling(page, {
    ...invoice,
    items: invoice.items.slice(0, 4),
    creditsUsed: 5,
  })
  await expect(summary.getByText('Credits applied')).toBeVisible()
  await expect(summary.getByText('-$5.00', { exact: true })).toBeVisible()
  await expect(
    summary
      .getByText('Total', { exact: true })
      .locator('..')
      .getByText('$20.00', { exact: true }),
  ).toBeVisible()
})

test('shows a recorded-total fallback for a legacy invoice', async ({
  page,
}) => {
  const summary = await mockBilling(page, {
    ...invoice,
    items: [],
    status: 'succeeded',
    grossAmount: 49.5,
    creditsUsed: 5,
  })
  await expect(
    summary.getByText('Recorded charges; detailed pricing unavailable.'),
  ).toBeVisible()
  await expect(summary.getByText('$54.50', { exact: true })).toBeVisible()
  await expect(summary.getByText('$49.50', { exact: true })).toBeVisible()
  await expect(summary.getByText('Historical plan price')).toHaveCount(0)
})

test('does not invent charges when no invoice exists yet', async ({ page }) => {
  const summary = await mockBilling(page, null)
  await expect(summary.getByText('No invoice yet.')).toBeVisible()
  await expect(summary.getByText('Total', { exact: true })).toHaveCount(0)
})

test('does not quote an unpriced legacy draft as a zero charge', async ({
  page,
}) => {
  const summary = await mockBilling(page, { ...invoice, items: [], amount: 25 })
  await expect(
    summary.getByText('Invoice breakdown unavailable.'),
  ).toBeVisible()
  await expect(summary.getByText('Total', { exact: true })).toHaveCount(0)
})

test('preserves a paid zero invoice total in payment history', async ({
  page,
}) => {
  await mockBilling(page, invoice, {
    ...invoice,
    $id: 'paid-invoice',
    amount: 999,
    grossAmount: 0,
    status: 'succeeded',
    $createdAt: '2026-11-01T00:00:00.000+00:00',
  })
  const history = page.locator('#payment-history')
  await expect(history.getByText('$0.00', { exact: true })).toBeVisible()
  await expect(history.getByText('$999.00')).toHaveCount(0)
})

test('keeps saved project charges and usage quantities when project names are unavailable', async ({
  page,
}) => {
  const summary = await mockBilling(page, invoice, undefined, null)
  await summary.getByRole('button', { name: /project-a/ }).click()
  await expect(summary.getByText('Recorded project bandwidth')).toBeVisible()
  await expect(summary.getByText('1.5 GB / 1 GB')).toBeVisible()
  // Project row, its line item and the projects subtotal above the org-level adjustments.
  await expect(summary.getByText('$10.01', { exact: true })).toHaveCount(3)
  await expect(
    summary.getByText('Projects subtotal').locator('..').getByText('$10.01'),
  ).toBeVisible()
})

test("splits a project's recorded storage by what holds it", async ({
  page,
}) => {
  const recorded = (resourceId: string, quantity: number) => ({
    type: 'usage',
    description: resourceId,
    amount: 0,
    projectId: 'project-a',
    resourceId,
    quantity,
  })
  const summary = await mockBilling(page, {
    ...invoice,
    items: [
      ...invoice.items,
      recorded('storage', 3_000_000_000),
      recorded('filesStorage', 2_000_000_000),
      recorded('databasesStorage', 1_000_000_000),
    ],
  })
  await summary.getByRole('button', { name: /Production API/ }).click()
  await expect(summary.getByText('3 GB / 2 GB')).toBeVisible()
  await expect(
    summary.getByRole('img', { name: 'Buckets 66.7%, Databases 33.3%' }),
  ).toBeVisible()
})

test('keeps unmapped project line items in the project subtotal and details', async ({
  page,
}) => {
  const summary = await mockBilling(page, {
    ...invoice,
    items: [
      ...invoice.items,
      {
        type: 'addon',
        projectId: 'project-a',
        description: 'Recorded custom charge',
        amount: 123,
      },
    ],
  })
  const button = summary.getByRole('button', { name: /Production API/ })
  await expect(button).toContainText('$11.24')
  await button.click()
  await expect(summary.getByText('Recorded custom charge')).toBeVisible()
  await expect(
    summary
      .getByText('Recorded custom charge')
      .locator('..')
      .getByText('$1.23'),
  ).toBeVisible()
})

test('lists every project with its name, charged ones first, across pages', async ({
  page,
}) => {
  const many = Array.from({ length: 11 }, (_, index) => ({
    $id: `project-${index + 1}`,
    name: `Project ${index + 1}`,
    teamId: orgId,
  }))
  const summary = await mockBilling(
    page,
    {
      ...invoice,
      items: invoice.items.map((item) =>
        item.projectId ? { ...item, projectId: 'project-11' } : item,
      ),
    },
    undefined,
    many,
  )
  // The charged project is last in the projects list but sorts first by cost.
  const project = summary.getByRole('button', {
    name: 'Project 11 $10.01',
    exact: true,
  })
  await expect(project).toBeVisible()
  await expect(
    summary.getByRole('button', { name: 'Project 1 $0.00', exact: true }),
  ).toBeVisible()
  await project.click()
  await expect(summary.getByText('Recorded project bandwidth')).toBeVisible()
  // Project row, its line item and the projects subtotal above the org-level adjustments.
  await expect(summary.getByText('$10.01', { exact: true })).toHaveCount(3)
  await expect(
    summary.getByText('Projects subtotal').locator('..').getByText('$10.01'),
  ).toBeVisible()
  await summary
    .getByRole('button', { name: 'Go to next page', exact: true })
    .click()
  await expect(
    summary.getByRole('button', { name: 'Project 10 $0.00', exact: true }),
  ).toBeVisible()
})

test('a Free organization without an invoice keeps its usage from the aggregation', async ({
  page,
}) => {
  const bandwidth = { resourceId: 'bandwidth', value: 1500000000, amount: 0 }
  const summary = await mockBilling(page, null, undefined, projects, {
    $id: 'free-aggregation',
    amount: 0,
    resources: [bandwidth],
    breakdown: [
      {
        $id: 'project-a',
        name: 'Production API',
        amount: 0,
        resources: [bandwidth],
      },
    ],
  })
  await expect(summary.getByText('1.5 GB / 5 GB').first()).toBeVisible()
  await expect(
    summary.getByRole('button', { name: /Production API/ }),
  ).toBeVisible()
})

test('an invoiced organization whose plan is not billed per project keeps its project usage from the aggregation', async ({
  page,
}) => {
  const requested: string[] = []
  page.on('request', (request) =>
    requested.push(appwriteApiPath(request.url())),
  )
  const bandwidth = { resourceId: 'bandwidth', value: 1500000000, amount: 0 }
  const summary = await mockBilling(
    page,
    {
      ...invoice,
      items: [
        invoice.items[0],
        {
          type: 'usage',
          description: 'Bandwidth',
          amount: 0,
          resourceId: 'bandwidth',
          quantity: 1500000000,
        },
      ],
    },
    undefined,
    projects,
    {
      $id: 'free-aggregation',
      amount: 0,
      resources: [bandwidth],
      breakdown: [
        {
          $id: 'project-a',
          name: 'Production API',
          amount: 0,
          resources: [bandwidth],
        },
      ],
    },
    true,
  )
  const project = summary.getByRole('button', { name: /Production API/ })
  await project.click()
  await expect(project.locator('..').getByText('1.5 GB / 5 GB')).toBeVisible()
  expect(
    requested.some((path) => path.endsWith('/aggregations/free-aggregation')),
  ).toBe(true)
})

test('an aggregation outage shows usage as unavailable and retries only usage', async ({
  page,
}) => {
  const bandwidth = { resourceId: 'bandwidth', value: 1500000000, amount: 0 }
  const summary = await mockBilling(page, null, undefined, projects, 503)
  await expect(
    summary.getByText('Usage unavailable', { exact: true }),
  ).toBeVisible()
  await page.route(
    `${env.VITE_APPWRITE_ENDPOINT}/organizations/${orgId}/aggregations/free-aggregation**`,
    async (route) => {
      await route.fulfill({
        status: 200,
        headers: {
          'access-control-allow-origin': 'http://localhost:4173',
          'access-control-allow-credentials': 'true',
          'access-control-allow-methods': 'GET,OPTIONS',
          'access-control-allow-headers':
            route.request().headers()['access-control-request-headers'] ?? '*',
        },
        contentType: 'application/json',
        body: JSON.stringify({
          $id: 'free-aggregation',
          amount: 0,
          resources: [bandwidth],
          breakdown: [
            {
              $id: 'project-a',
              name: 'Production API',
              amount: 0,
              resources: [bandwidth],
            },
          ],
        }),
      })
    },
  )
  await summary.getByRole('button', { name: 'Try again', exact: true }).click()
  await expect(
    summary.getByText('Usage unavailable', { exact: true }),
  ).toBeHidden()
  await expect(summary.getByText('1.5 GB / 5 GB').first()).toBeVisible()
  await expect(
    summary.getByRole('button', { name: /Production API/ }),
  ).toBeVisible()
})

test('names a charged project that is only on the second page of the projects list', async ({
  page,
}) => {
  const many = Array.from({ length: 1001 }, (_, index) => ({
    $id: `project-${index + 1}`,
    name: `Project ${index + 1}`,
    teamId: orgId,
  }))
  const summary = await mockBilling(
    page,
    {
      ...invoice,
      items: invoice.items.map((item) =>
        item.projectId ? { ...item, projectId: 'project-1001' } : item,
      ),
    },
    undefined,
    many,
  )
  await expect(
    summary.getByRole('button', { name: 'Project 1001 $10.01', exact: true }),
  ).toBeVisible()
})

test('an invoice-backed summary adds one project-list request and no aggregation request', async ({
  page,
}) => {
  const count = async (target: typeof page, freeUsage?: object) => {
    const paths: string[] = []
    target.on('request', (request) =>
      paths.push(appwriteApiPath(request.url())),
    )
    const summary = await mockBilling(
      target,
      freeUsage ? null : invoice,
      undefined,
      projects,
      freeUsage,
    )
    await expect(
      summary.getByRole('button', { name: /Production API/ }),
    ).toBeVisible()
    return {
      projectLists: paths.filter((path) => path === '/organization/projects')
        .length,
      aggregations: paths.filter((path) => path.includes('/aggregations/'))
        .length,
    }
  }
  const bandwidth = { resourceId: 'bandwidth', value: 1500000000, amount: 0 }
  // A Free organization's summary reads the aggregation and lists no projects,
  // as every summary did before it read invoice lines.
  const before = await count(await page.context().newPage(), {
    $id: 'free-aggregation',
    amount: 0,
    resources: [bandwidth],
    breakdown: [
      {
        $id: 'project-a',
        name: 'Production API',
        amount: 0,
        resources: [bandwidth],
      },
    ],
  })
  const after = await count(page)
  expect(after.aggregations).toBe(0)
  expect(after.projectLists).toBe(before.projectLists + 1)
})

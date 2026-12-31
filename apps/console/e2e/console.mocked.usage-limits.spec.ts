import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { CONSOLE_SESSION_COOKIE_NAME } from '../src/lib/console-session-cookie'
import { RUNTIME_CONFIG_WINDOW_KEY } from '../src/lib/runtime-config-shared'

const ORGANIZATION_ID = 'usagelimitsorg0001'
const AGGREGATION_ID = 'aggregation0001'

const FREE_PLAN = {
  $id: 'tier-0',
  name: 'Free',
  price: 0,
  order: 0,
  selfService: true,
  usagePerProject: false,
  bandwidth: 5,
  storage: 2,
  users: 75_000,
  executions: 750_000,
  databasesReads: 500_000,
  databasesWrites: 250_000,
  GBHours: 100,
  imageTransformations: -1,
  addons: { projects: { limit: 2, planIncluded: 2, supported: false } },
}

const PRO_PLAN = {
  $id: 'tier-1',
  name: 'Pro',
  price: 25,
  order: 1,
  selfService: true,
  usagePerProject: true,
  addons: { projects: { planIncluded: 1, supported: true } },
}

/**
 * Accounts the upgrade column experiment puts in each variant: `header` keeps
 * the header Upgrade button, `column` swaps it for the usage column. Both
 * keep the account menu's Upgrade button.
 */
const ACCOUNTS = {
  header: 'header-account-1',
  column: 'column-account-1',
} as const

/** A time inside the experiment's 14 days. */
const DURING_EXPERIMENT = new Date('2026-12-30T12:00:00Z')

type Scenario = {
  plan: typeof FREE_PLAN | typeof PRO_PLAN
  accountId?: string
  /** Browser time; inside the experiment unless given. */
  now?: Date
  /** Open Debug mode, so the debug menu is in the page. */
  debug?: boolean
  roles?: string[]
  scopes?: string[]
  /** Hold the usage aggregation back until this settles. */
  usageArrives?: Promise<void>
}

type Captured = [string, Record<string, unknown> | undefined]

/** The projects list of an organization on `plan`, with Free usage close to its caps. */
async function openProjects(page: Page, scenario: Scenario) {
  const baseURL = String(test.info().project.use.baseURL)
  await page.clock.setFixedTime(scenario.now ?? DURING_EXPERIMENT)
  await page.route('https://plausible.test/**', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: '' }),
  )
  if (scenario.debug) {
    await page.addInitScript(() => {
      localStorage.setItem('debug:modeOpen', 'true')
    })
  }
  await page.addInitScript((key) => {
    localStorage.setItem('screenshot:modeOpen', 'false')
    localStorage.setItem('debug:consoleProfile', 'cloud')
    // Analytics on, with a Plausible stub that records each call.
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
  await page.context().addCookies([
    {
      name: CONSOLE_SESSION_COOKIE_NAME,
      value: 'mock-session',
      url: baseURL,
    },
  ])

  const origin = new URL(baseURL).origin
  const now = new Date()
  const createdAt = now.toISOString()
  const organization = {
    $id: ORGANIZATION_ID,
    $createdAt: createdAt,
    $updatedAt: createdAt,
    name: 'Personal Projects',
    prefs: {},
    status: 'active',
    total: 1,
    billingPlan: scenario.plan.$id,
    billingPlanId: scenario.plan.$id,
    billingAggregationId: AGGREGATION_ID,
    billingCurrentInvoiceDate: new Date(
      now.getTime() - 10 * 24 * 60 * 60 * 1000,
    ).toISOString(),
    billingNextInvoiceDate: new Date(
      now.getTime() + 20 * 24 * 60 * 60 * 1000,
    ).toISOString(),
  }
  const project = {
    $id: 'project0001',
    $createdAt: createdAt,
    $updatedAt: createdAt,
    name: 'Storefront',
    teamId: ORGANIZATION_ID,
    region: 'fra',
    status: 'active',
    platforms: [],
  }
  const responses: Record<string, unknown> = {
    '/account': {
      $id: scenario.accountId ?? ACCOUNTS.column,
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
      prefs: {
        organization: ORGANIZATION_ID,
        // Past the sign-up onboarding flow, which would open first.
        'console.onboarding': JSON.stringify({ completedAt: createdAt }),
      },
      targets: [],
      accessedAt: createdAt,
    },
    '/account/prefs': {},
    '/account/sessions': { total: 0, sessions: [] },
    '/console/variables': {},
    '/health/version': { version: '1.9.0' },
    '/locale': { countryCode: 'US', eu: false },
    '/teams': { total: 1, teams: [organization] },
    '/organizations': { total: 1, teams: [organization] },
    [`/teams/${ORGANIZATION_ID}`]: organization,
    [`/organizations/${ORGANIZATION_ID}`]: organization,
    [`/organizations/${ORGANIZATION_ID}/plan`]: scenario.plan,
    [`/organizations/${ORGANIZATION_ID}/roles`]: {
      roles: scenario.roles ?? ['owner'],
      scopes: scenario.scopes ?? [
        'projects.read',
        'projects.write',
        'billing.read',
        'billing.write',
      ],
    },
    [`/organizations/${ORGANIZATION_ID}/aggregations/${AGGREGATION_ID}`]: {
      $id: AGGREGATION_ID,
      amount: 0,
      breakdown: [],
      resources: [
        // 92% of the 5 GB bandwidth cap.
        { resourceId: 'bandwidth', value: 4_600_000_000, amount: 0 },
        // Over the 500K database reads cap.
        { resourceId: 'databasesReads', value: 510_000, amount: 0 },
        // 10% of 2 GB storage.
        { resourceId: 'storage', value: 200_000_000, amount: 0 },
        { resourceId: 'executions', value: 7_500, amount: 0 },
      ],
    },
    [`/teams/${ORGANIZATION_ID}/memberships`]: {
      total: 0,
      memberships: [],
    },
    '/projects': { total: 1, projects: [project] },
    '/organization/projects': { total: 1, projects: [project] },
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
    // Never send requests to a real API or other external services.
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
    if (path.includes('/aggregations/')) await scenario.usageArrives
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

  await page.goto(`/organizations/${ORGANIZATION_ID}`)
  await expect(
    page.getByText('Storefront', { exact: true }).first(),
  ).toBeVisible()
  return page.getByRole('complementary', { name: 'Plan usage' })
}

function headerUpgrade(page: Page) {
  return page.locator('[data-analytics="header-upgrade"]')
}

async function exposures(page: Page) {
  const events = await page.evaluate(
    () =>
      JSON.parse(sessionStorage.getItem('__analytics') ?? '[]') as Captured[],
  )
  return events
    .filter(([name]) => name === 'Experiment Exposed')
    .map(([, props]) => ({
      experiment: props?.experiment,
      variant: props?.variant,
    }))
}

for (const [variant, accountId, shows] of [
  ['header', ACCOUNTS.header, { header: true, column: false }],
  ['column', ACCOUNTS.column, { header: false, column: true }],
] as const) {
  test(`the ${variant} variant shows ${
    shows.header ? 'the header button' : 'the usage column'
  } and the account menu button`, async ({ page }) => {
    const usage = await openProjects(page, { plan: FREE_PLAN, accountId })

    await expect(usage).toHaveCount(shows.column ? 1 : 0)
    await expect(headerUpgrade(page)).toHaveCount(shows.header ? 1 : 0)
    await expect
      .poll(() => exposures(page))
      .toEqual([{ experiment: 'upgrade-column-2026-12', variant }])

    await page.locator('[data-analytics="user-menu"]').click()
    await expect(
      page.getByRole('menu').locator('[data-analytics="account-menu-upgrade"]'),
    ).toBeVisible()
  })
}

test('after the experiment, a Free organization keeps the header button', async ({
  page,
}) => {
  const usage = await openProjects(page, {
    plan: FREE_PLAN,
    accountId: ACCOUNTS.column,
    now: new Date('2027-01-06T20:00:00Z'),
  })

  await expect(headerUpgrade(page)).toHaveCount(1)
  await expect(usage).toHaveCount(0)
  expect(await exposures(page)).toEqual([])
})

test('a Free organization sees the limits it is closest to first', async ({
  page,
}) => {
  const usage = await openProjects(page, { plan: FREE_PLAN })

  await expect(usage).toBeVisible()
  await expect(usage.getByText('Free plan')).toBeVisible()

  const rows = usage.locator('[data-usage-limit]')
  await expect(rows.first()).toHaveAttribute(
    'data-usage-limit',
    'databasesReads',
  )
  // Seven rows until Show more.
  await expect(rows).toHaveCount(7)
  const more = usage.getByRole('button', { name: 'Show more' })
  await expect(more).toHaveAttribute('aria-expanded', 'false')
  await more.click()
  await expect(rows).toHaveCount(8)
  await expect(
    usage.getByRole('button', { name: 'Show less' }),
  ).toHaveAttribute('aria-expanded', 'true')

  const order = await rows.evaluateAll((elements) =>
    elements.map((element) => [
      element.getAttribute('data-usage-limit'),
      element.getAttribute('data-status'),
    ]),
  )
  expect(order.slice(0, 4)).toEqual([
    ['databasesReads', 'reached'],
    ['bandwidth', 'approaching'],
    ['projects', 'ok'],
    ['storage', 'ok'],
  ])
  // Unavailable on Free, so there is no limit to approach.
  expect(order.map(([id]) => id)).not.toContain('imageTransformations')
  await expect(rows.nth(0)).toContainText('102%')
  await expect(rows.nth(1)).toContainText('92%')
  await expect(rows.nth(2)).toContainText('50%')
  await expect(rows.nth(0)).toContainText('Limit reached')
  await expect(rows.nth(1)).toContainText('Near limit')

  await expect(usage.getByRole('link', { name: 'Upgrade' })).toHaveAttribute(
    'href',
    `/upgrade?orgId=${ORGANIZATION_ID}`,
  )
  await expect(usage.getByRole('link', { name: 'View usage' })).toHaveAttribute(
    'href',
    `/organizations/${ORGANIZATION_ID}/settings/billing#current-cycle-usage`,
  )
})

test('the usage card keeps its height when usage arrives', async ({ page }) => {
  let arrive = () => {}
  const usageArrives = new Promise<void>((resolve) => {
    arrive = resolve
  })
  const usage = await openProjects(page, { plan: FREE_PLAN, usageArrives })

  await expect(usage.locator('[aria-busy="true"]')).toBeVisible()
  const loading = await usage.boundingBox()
  arrive()
  await expect(usage.locator('[data-usage-limit]')).toHaveCount(7)
  const loaded = await usage.boundingBox()

  expect(loaded?.height).toBe(loading?.height)
})

test('Debug → A/B tests lists the test and switches this browser to another variant', async ({
  page,
}) => {
  const usage = await openProjects(page, {
    plan: FREE_PLAN,
    accountId: ACCOUNTS.header,
    debug: true,
  })
  await expect(usage).toHaveCount(0)
  await expect(headerUpgrade(page)).toHaveCount(1)

  await page.getByRole('button', { name: 'Debug menu', exact: true }).click()
  await page.getByRole('option', { name: /^A\/B tests\b/ }).click()
  const test = page.locator('[data-ab-test="upgrade-column-2026-12"]')
  await expect(test.getByText('Upgrade column')).toBeVisible()
  await expect(test.getByText('Running')).toBeVisible()
  const picker = test.getByRole('combobox', { name: 'Upgrade column' })
  await expect(picker).toHaveValue('')
  await expect(picker.locator('option').first()).toHaveText('Assigned (header)')

  await picker.selectOption('column')
  await expect(test.getByText('picked in this browser')).toBeVisible()
  await expect(usage).toHaveCount(1)
  await expect(headerUpgrade(page)).toHaveCount(0)

  await picker.selectOption('')
  await expect(usage).toHaveCount(0)
  await expect(headerUpgrade(page)).toHaveCount(1)
  // The exposure was the assigned variant's, before anything was picked.
  expect(await exposures(page)).toEqual([
    { experiment: 'upgrade-column-2026-12', variant: 'header' },
  ])
})

test('a paid organization has no usage column and is not in the experiment', async ({
  page,
}) => {
  const usage = await openProjects(page, { plan: PRO_PLAN })

  await expect(usage).toHaveCount(0)
  expect(await exposures(page)).toEqual([])
})

test('a member who cannot see billing has no usage column', async ({
  page,
}) => {
  const usage = await openProjects(page, {
    plan: FREE_PLAN,
    roles: ['developer'],
    scopes: ['projects.read', 'projects.write'],
  })

  await expect(usage).toHaveCount(0)
})

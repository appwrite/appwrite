import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * What the project's endpoint checks raised, read back. Monitors → Uptime's
 * bottom lines are asserted against what the mocked alerts add up to: uptime
 * against the target, the error budget, incidents and each endpoint's row. An
 * open alert lives in the page link, so the link can be shared and reopens it.
 *
 * The Appwrite API is mocked at the network layer and the real console pages are
 * asserted.
 */

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** The page measures against the real clock, so the fixtures are laid out from it. */
const NOW = Date.now()
const ago = (milliseconds: number) => new Date(NOW - milliseconds).toISOString()

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'monitors.read',
  'monitors.write',
  'billing.read',
] as Models.Roles['scopes']

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: ago(400 * DAY),
  $updatedAt: ago(DAY),
  name: 'Demo Operator',
  registration: ago(400 * DAY),
  status: true,
  labels: [],
  passwordUpdate: ago(400 * DAY),
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: ago(0),
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: ago(400 * DAY),
  $updatedAt: ago(DAY),
  name: 'Acme',
  billingPlan: 'tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: ago(400 * DAY),
  $updatedAt: ago(DAY),
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
} satisfies Partial<Models.Project>

type Probe = 'http' | 'dns' | 'tcp' | 'smtp'

/** An endpoint check as the API returns it, last checked 20 seconds ago. */
function check(
  id: string,
  name: string,
  type: Probe,
  target: Record<string, unknown>,
  extra: Record<string, unknown> = {},
) {
  return {
    $id: id,
    $createdAt: ago(120 * DAY),
    $updatedAt: ago(DAY),
    name,
    projectId: PROJECT_ID,
    rules: [],
    type,
    resourceType: '',
    resourceId: '',
    window: 0,
    cooldown: 3600,
    enabled: true,
    notify: ['owner'],
    escalationId: '',
    severity: 'error',
    status: 'ok',
    value: null,
    evaluatedAt: ago(20_000),
    alertId: '',
    triggeredAt: null,
    interval: 60,
    timeout: 10,
    url: '',
    method: null,
    headers: {},
    body: '',
    domain: '',
    record: null,
    resolver: '',
    host: '',
    port: 0,
    tlsMode: null,
    result: 'ok',
    latency: 120,
    code: null,
    certificateExpiresAt: null,
    ...target,
    ...extra,
  }
}

function checks({ checkoutDown = false } = {}) {
  return [
    check('monitor00000000000000001', 'Storefront', 'http', {
      url: 'https://storefront.acme.dev',
      method: 'GET',
      latency: 142,
      code: 200,
      // A 30-day Cloud certificate partway through, before its renewal: no warning.
      certificateExpiresAt: ago(-12 * DAY - HOUR),
    }),
    check(
      'monitor00000000000000002',
      'Checkout API',
      'http',
      {
        url: 'https://api.acme.dev/v1/health',
        method: 'GET',
        latency: 88,
        code: 200,
        // Past when any renewal would have replaced it, so its row says so.
        certificateExpiresAt: ago(-5 * DAY - HOUR),
      },
      checkoutDown
        ? {
            status: 'firing',
            result: 'status_mismatch',
            code: 503,
            latency: 1840,
            alertId: 'alert000000000000000099',
            triggeredAt: ago(14 * MINUTE),
          }
        : {},
    ),
    check('monitor00000000000000003', 'Auth', 'http', {
      url: 'https://auth.acme.dev/health',
      method: 'GET',
      latency: 63,
      code: 200,
    }),
    check('monitor00000000000000004', 'Apex domain', 'dns', {
      domain: 'acme.dev',
      record: 'A',
      latency: 21,
    }),
    check('monitor00000000000000005', 'Mail', 'smtp', {
      host: 'mail.acme.dev',
      port: 587,
      tlsMode: 'auto',
      latency: 310,
    }),
    // Created twelve days ago: the start of its bars reads as no data.
    check(
      'monitor00000000000000006',
      'Primary database',
      'tcp',
      { host: 'db.acme.dev', port: 5432, latency: 9 },
      { $createdAt: ago(12 * DAY) },
    ),
  ]
}

/** An endpoint check's alert carries the check's name. */
const CHECK_NAMES: Record<string, string> = {
  monitor00000000000000001: 'Storefront',
  monitor00000000000000002: 'Checkout API',
  monitor00000000000000003: 'Auth',
  monitor00000000000000005: 'Mail',
}

/** Fires on any status but 200, or a certificate about to expire. */
const EXPECTS_200 = JSON.stringify({
  method: 'or',
  values: [
    { method: 'notEqual', attribute: 'statusCode', values: [200] },
    { method: 'lessThan', attribute: 'certificateDays', values: [7] },
  ],
})

/** A resolved alert of a check: opened `start` ago, open for `length`. */
function alert(
  id: string,
  monitorId: string,
  start: number,
  length: number | null,
  extra: Record<string, unknown> = {},
) {
  return {
    $id: id,
    $createdAt: ago(start),
    $updatedAt: ago(length === null ? 0 : start - length),
    monitorId,
    projectId: PROJECT_ID,
    name: CHECK_NAMES[monitorId] ?? 'alert',
    status: length === null ? 'firing' : 'resolved',
    resolvedAt: length === null ? null : ago(start - length),
    acknowledgedAt: null,
    acknowledgedBy: '',
    acknowledgedByName: '',
    escalationId: '',
    escalationStep: 0,
    escalationRound: 0,
    escalatesAt: null,
    rules: [],
    severity: 'error',
    metric: null,
    comparator: null,
    threshold: 0,
    value: 0,
    peak: 0,
    type: 'http',
    resourceType: '',
    resourceId: '',
    notifications: 1,
    latency: 0,
    result: 'connect_timeout',
    ...extra,
  }
}

/**
 * Six incidents in the last 30 days: 78 minutes down in all, 13 minutes to
 * recover on average, 47 minutes the longest, the latest three days ago.
 */
function alerts({ checkoutDown = false } = {}) {
  const list = [
    alert(
      'alert000000000000000001',
      'monitor00000000000000001',
      9 * DAY + 3 * HOUR,
      18 * MINUTE,
    ),
    alert(
      'alert000000000000000002',
      'monitor00000000000000001',
      22 * DAY,
      4 * MINUTE,
    ),
    alert(
      'alert000000000000000003',
      'monitor00000000000000002',
      3 * DAY + 2 * HOUR,
      2 * MINUTE,
    ),
    alert(
      'alert000000000000000004',
      'monitor00000000000000002',
      11 * DAY,
      6 * MINUTE,
      { result: 'status_mismatch', rules: [EXPECTS_200] },
    ),
    alert(
      'alert000000000000000005',
      'monitor00000000000000002',
      17 * DAY,
      MINUTE,
    ),
    alert(
      'alert000000000000000006',
      'monitor00000000000000005',
      15 * DAY,
      47 * MINUTE,
      { type: 'smtp' },
    ),
    // Older than the default period: it must not count.
    alert(
      'alert000000000000000007',
      'monitor00000000000000003',
      45 * DAY,
      3 * HOUR,
    ),
  ]
  if (checkoutDown) {
    list.push(
      alert(
        'alert000000000000000099',
        'monitor00000000000000002',
        14 * MINUTE,
        null,
        {
          result: 'status_mismatch',
          code: 503,
          checkedAt: ago(14 * MINUTE),
          rules: [EXPECTS_200],
        },
      ),
    )
  }
  return list
}

type Decoded = { method: string; attribute?: string; values?: unknown[] }

/** Applies the filters of an alerts list request, newest first. */
function filterAlerts(list: ReturnType<typeof alerts>, url: URL) {
  const queries = [...url.searchParams.entries()]
    .filter(([key]) => key.startsWith('queries'))
    .map(([, value]) => JSON.parse(value) as Decoded)
  const read = (item: Record<string, unknown>, attribute: string) => {
    const value = item[attribute]
    return attribute === '$createdAt' || attribute === 'resolvedAt'
      ? value
        ? Date.parse(String(value))
        : null
      : value
  }
  return list
    .filter((item) =>
      queries.every(({ method, attribute, values = [] }) => {
        if (!attribute) return true
        const value = read(item, attribute)
        const bound =
          attribute === '$createdAt' || attribute === 'resolvedAt'
            ? Date.parse(String(values[0]))
            : values[0]
        switch (method) {
          case 'equal':
            return values.includes(value)
          case 'greaterThanEqual':
            return value !== null && (value as number) >= (bound as number)
          case 'lessThan':
            return value !== null && (value as number) < (bound as number)
          default:
            return true
        }
      }),
    )
    .sort((a, b) => Date.parse(b.$createdAt) - Date.parse(a.$createdAt))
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

/** Every `/v1` call, on any host, is answered here; the app itself is served live. */
async function mockAppwriteApi(
  page: Page,
  { monitors, list }: { monitors: unknown[]; list: ReturnType<typeof alerts> },
) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    if (!apiPath || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (apiPath === '/monitors' && request.method() === 'GET')
      return json(200, { total: monitors.length, monitors })
    if (apiPath.startsWith('/monitors/') && request.method() === 'GET') {
      const monitor = monitors.find(
        (item) => (item as { $id: string }).$id === apiPath.split('/')[2],
      )
      if (monitor) return json(200, monitor)
    }
    if (apiPath === '/alerts' && request.method() === 'GET') {
      const found = filterAlerts(list, url)
      return json(200, { total: found.length, alerts: found })
    }
    if (apiPath.startsWith('/alerts/') && request.method() === 'GET') {
      const found = list.find((item) => item.$id === apiPath.split('/')[2])
      if (found) return json(200, found)
      // A lookup takes a moment, so the lazily loaded toaster is up to say it failed.
      await new Promise((resolve) => setTimeout(resolve, 2_000))
      return json(404, {
        message: 'Alert with the requested ID could not be found.',
        code: 404,
        type: 'alert_not_found',
        version: '1.0',
      })
    }

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '1.8.0' })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, { roles: OWNER_ROLES, scopes: OWNER_SCOPES })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT_ID}` ||
      apiPath === `/projects/${PROJECT_ID}/console-access`
    )
      return json(200, PROJECT)

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

async function setup(
  page: Page,
  options: { checkoutDown?: boolean; empty?: boolean; uptime?: boolean } = {},
) {
  // The tab is behind the internal `uptime` flag; tests switch it on unless told not to.
  await page.addInitScript((uptime) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { uptime } }),
    )
    window.localStorage.setItem('debug:showConstruction', 'false')
  }, options.uptime ?? true)
  await mockAppwriteApi(page, {
    monitors: options.empty ? [] : checks(options),
    list: options.empty ? [] : alerts(options),
  })
}

async function openUptime(page: Page, search = '') {
  await page.goto(`/projects/${PROJECT_ID}/monitors/uptime${search}`, {
    waitUntil: 'domcontentloaded',
  })
  await expect(page.getByRole('heading', { name: 'Endpoints' })).toBeVisible({
    timeout: 30_000,
  })
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: 'disabled', fullPage: true }),
    contentType: 'image/png',
  })
}

/** A stat tile's value, found by its label. */
function tile(page: Page, label: string) {
  return page
    .getByText(label, { exact: true })
    .locator('xpath=ancestor::div[contains(@class,"px-4")][1]')
}

test.describe('monitors uptime (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1100 })
  })

  test('stays hidden while its flag is off', async ({ page }) => {
    await setup(page, { uptime: false })
    await page.goto(`/projects/${PROJECT_ID}/monitors/uptime`, {
      waitUntil: 'domcontentloaded',
    })

    // A direct link lands on Monitors, which has no Uptime tab.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/?(\\?.*)?$`),
      { timeout: 30_000 },
    )
    await expect(page.getByRole('tab', { name: 'Alerts' })).toBeVisible()
    await expect(page.getByRole('tab', { name: 'Uptime' })).toHaveCount(0)
  })

  test('sums up healthy endpoints against the target', async ({ page }) => {
    await setup(page)
    await openUptime(page)

    await expect(page.getByRole('tab', { name: 'Uptime' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await expect(page.getByText('All endpoints are up')).toBeVisible()
    await expect(page.getByText('Meets 99.9% target')).toBeVisible()
    await expect(page.getByText(/^\d[\d dhms]* left$/)).toBeVisible()

    // Six incidents in the period; the one from 45 days ago is left out.
    await expect(tile(page, 'Incidents')).toContainText('6')
    await expect(tile(page, 'Downtime')).toContainText('1h 18m')
    await expect(tile(page, 'Mean time to recover')).toContainText('13m')
    await expect(tile(page, 'Longest incident')).toContainText('47m')
    await expect(tile(page, 'Last incident')).toContainText('3 days ago')

    const rows = page.locator('ul li a[href*="/monitors/monitor"]')
    await expect(rows).toHaveCount(6)
    // Clean endpoints read 100%. Only a certificate that missed its renewal
    // warns; one partway through a 30-day life does not.
    await expect(rows.filter({ hasText: 'Auth' })).toContainText('100%')
    const checkout = rows.filter({ hasText: 'Checkout API' })
    await expect(checkout).toContainText('Certificate expires in 5 days')
    await expect(rows.filter({ hasText: 'Storefront' })).not.toContainText(
      'Certificate',
    )
    // The address drops the usual GET and https://; hovering gives it in full.
    await expect(
      checkout.getByText('api.acme.dev/v1/health', { exact: true }),
    ).toBeVisible()
    await expect(
      checkout.locator('[title="GET https://api.acme.dev/v1/health"]'),
    ).toHaveCount(1)
    await expect(page.getByText('Degraded', { exact: true })).toBeVisible()

    await attachScreenshot(page, 'uptime-healthy')
  })

  test('leads with the endpoint that is down', async ({ page }) => {
    await setup(page, { checkoutDown: true })
    await openUptime(page)

    await expect(page.getByText('Checkout API is down')).toBeVisible()
    await expect(tile(page, 'Last incident')).toContainText('Ongoing')
    const first = page.locator('ul li a[href*="/monitors/monitor"]').first()
    await expect(first).toContainText('Checkout API')
    await expect(first).toContainText('Unexpected status code')

    await attachScreenshot(page, 'uptime-down')
  })

  test('keeps the target in the link', async ({ page }) => {
    await setup(page)
    await openUptime(page)

    // While the page settles, the terminal panel's layout dispatches window
    // resize events, and a resize closes an open select: reopen it until the
    // option is picked.
    await expect(async () => {
      await page.getByRole('combobox', { name: 'Uptime target' }).click()
      await page
        .getByRole('option', { name: '99.99%' })
        .click({ timeout: 2_000 })
    }).toPass({ timeout: 30_000 })
    await expect(page).toHaveURL(/target=99\.99/)
    await expect(page.getByText('Below 99.99% target')).toBeVisible()
    await expect(page.getByText(/^\d[\d dhms]* over$/)).toBeVisible()

    // Opening the link again reads the same target.
    await openUptime(page, '?target=99.99')
    await expect(page.getByText('Below 99.99% target')).toBeVisible()
  })

  test('without endpoint checks, offers to create one', async ({ page }) => {
    await setup(page, { empty: true })
    await page.goto(`/projects/${PROJECT_ID}/monitors/uptime`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByText('See how reliable your endpoints are'),
    ).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Create endpoint check' }).click()
    // The create form opens on an HTTP check.
    await expect(page).toHaveURL(new RegExp(`/projects/${PROJECT_ID}/monitors`))
    await expect(
      page.getByRole('heading', { name: 'Create monitor' }),
    ).toBeVisible()
    await expect(page.getByRole('radio', { name: 'HTTP' })).toBeChecked()
  })
})

test.describe('alert links (mocked API)', () => {
  const MAIL_ALERT = 'alert000000000000000006'

  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1100 })
  })

  test('keeps the open alert in the link', async ({ page }) => {
    await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/monitors/alerts`, {
      waitUntil: 'domcontentloaded',
    })
    const drawer = page.getByRole('dialog')

    // Opening an alert from the feed names it in the link.
    await page
      .locator('ol')
      .getByRole('button', { name: /Mail/ })
      .click({ timeout: 30_000 })
    await expect(drawer.getByRole('heading', { name: 'Mail' })).toBeVisible()
    await expect(page).toHaveURL(new RegExp(`\\?alert=${MAIL_ALERT}$`))

    // The same link opens it again.
    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(drawer.getByRole('heading', { name: 'Mail' })).toBeVisible({
      timeout: 30_000,
    })

    // Closing it drops it from the link.
    await page.keyboard.press('Escape')
    await expect(drawer).toHaveCount(0)
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/alerts$`),
    )
  })

  test('opens a shared alert on its monitor page', async ({ page }) => {
    await setup(page)
    await page.goto(
      `/projects/${PROJECT_ID}/monitors/monitor00000000000000002?alert=alert000000000000000004`,
      { waitUntil: 'domcontentloaded' },
    )
    const drawer = page.getByRole('dialog')
    await expect(
      drawer.getByRole('heading', { name: 'Checkout API' }),
    ).toBeVisible({ timeout: 30_000 })

    await page.keyboard.press('Escape')
    await expect(drawer).toHaveCount(0)
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/monitor00000000000000002$`),
    )
  })

  test('leads with what the failing check found', async ({ page }) => {
    await setup(page, { checkoutDown: true })
    await page.goto(
      `/projects/${PROJECT_ID}/monitors/alerts?alert=alert000000000000000099`,
      { waitUntil: 'domcontentloaded' },
    )
    const drawer = page.getByRole('dialog')
    await expect(
      drawer.getByRole('heading', { name: 'Returned 503, expected 200' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(
      drawer.getByText('The server reported an error.'),
    ).toBeVisible()
    await attachScreenshot(page, 'alert-status-code')

    // Alerts from before the code was recorded still say what they found.
    for (const [id, finding] of [
      ['alert000000000000000004', 'Unexpected status code, expected 200'],
      [MAIL_ALERT, 'Connection timed out'],
    ]) {
      await page.goto(`/projects/${PROJECT_ID}/monitors/alerts?alert=${id}`, {
        waitUntil: 'domcontentloaded',
      })
      await expect(drawer.getByRole('heading', { name: finding })).toBeVisible({
        timeout: 30_000,
      })
      await expect(drawer.getByText(/undefined|null|NaN/)).toHaveCount(0)
    }
  })

  test('says when a linked alert is gone', async ({ page }) => {
    await setup(page)
    await page.goto(
      `/projects/${PROJECT_ID}/monitors/alerts?alert=alert000000000000000404`,
      { waitUntil: 'domcontentloaded' },
    )

    await expect(page.locator('[data-sonner-toast]').first()).toContainText(
      /could not be found/,
      { timeout: 30_000 },
    )
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/alerts$`),
    )
  })
})

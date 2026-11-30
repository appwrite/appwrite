import type { Locator, Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Shortcuts from usage. Usage charts draw a threshold: hovering shows a line
 * with a `+`, the `+` starts a draft whose grip drags the line, and the
 * draft's card opens Create monitor at that threshold. Function and site pages
 * have a Monitor menu of basic monitors scoped to them. Breakdown rows, in a
 * card or its Show more drawer, have a menu that filters by the value or
 * starts a firewall rule for it.
 *
 * The Appwrite API is mocked at the network layer and the real console pages are
 * asserted.
 */

const NOW = '2026-11-28T09:30:00.000+00:00'

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'monitors.read',
  'monitors.write',
  'rules.read',
  'rules.write',
  'billing.read',
] as Models.Roles['scopes']

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  // The last 24 hours at hourly buckets, so each point is one hour of requests.
  prefs: {
    'console.usageChart.dateRange': JSON.stringify({ preset: '24h' }),
    'console.usageChart.interval': '1h',
  },
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme',
  billingPlan: 'tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
} satisfies Partial<Models.Project>

const FUNCTION = {
  $id: 'func0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Checkout API',
  runtime: 'node-22',
  enabled: true,
  live: true,
  logging: true,
  deploymentId: 'deploy000000000000000001',
  execute: [],
  events: [],
  schedule: '',
  timeout: 15,
  entrypoint: 'src/main.js',
  commands: 'npm install',
  scopes: [],
  vars: [],
  specification: 's-0.5vcpu-512mb',
}

const SITE = {
  $id: 'site0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Storefront',
  framework: 'nextjs',
  enabled: true,
  live: true,
  logging: true,
  deploymentId: 'deploy000000000000000002',
  timeout: 15,
  vars: [],
  specification: 's-0.5vcpu-512mb',
}

/** The site's domain, serving its active deployment. */
const SITE_RULE = {
  $id: 'rule0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  domain: 'storefront.appwrite.network',
  type: 'deployment',
  trigger: 'manual',
  redirectUrl: '',
  redirectStatusCode: 301,
  deploymentId: SITE.deploymentId,
  deploymentResourceType: 'site',
  deploymentResourceId: SITE.$id,
  deploymentVcsProviderBranch: '',
  status: 'verified',
  logs: '',
  renewAt: '',
}

/** The busiest hour charted; the threshold starts just over it. */
/** A serverless TablesDB database: its monitor tab charts reads and writes. */
const DATABASE = {
  $id: 'db0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Orders',
  enabled: true,
  type: 'tablesdb',
}

/** A dedicated Postgres database: its monitor tab charts the instance. */
const POSTGRES = {
  $id: 'pg00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Primary',
  engine: 'postgres',
  type: 'postgres',
  status: 'ready',
  specification: 's-2vcpu-4gb',
  replicas: 0,
  region: 'fra',
}

/** Breakdown rows each dimension lists, busiest first. */
const BREAKDOWN_VALUES: Record<string, string[]> = {
  ip: [
    '203.0.113.7',
    '198.51.100.23',
    '192.0.2.44',
    '203.0.113.90',
    '198.51.100.8',
    '192.0.2.150',
    '203.0.113.12',
    '198.51.100.61',
  ],
  country: ['DE', 'US', 'FR', 'GB', 'IN', 'BR', 'JP', 'CA'],
}

const PEAK = 1234

/** Hourly points over the last day, peaking four hours ago. */
function hourlyPoints() {
  const hour = 3_600_000
  const now = Math.floor(Date.now() / hour) * hour
  return Array.from({ length: 24 }, (_, index) => ({
    time: new Date(now - (23 - index) * hour).toISOString(),
    value: index === 19 ? PEAK : 400 + ((index * 137) % 500),
  }))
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

/** Metrics a usage request names, as `metrics[0]=…&metrics[1]=…`. */
function requestedMetrics(url: URL): string[] {
  return [...url.searchParams.entries()]
    .filter(([key]) => key.startsWith('metrics'))
    .map(([, value]) => value)
}

/** A project-wide usage monitor as the API returns it, its condition in `rules`. */
function usageMonitor(
  id: string,
  name: string,
  metric: string,
  threshold: number,
  window: number,
) {
  return {
    $id: id,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    type: 'usage',
    enabled: true,
    status: 'ok',
    severity: 'warning',
    resourceType: '',
    resourceId: '',
    rules: [
      JSON.stringify({
        method: 'greaterThan',
        attribute: metric,
        values: [threshold],
      }),
    ],
    window,
    cooldown: 3600,
    notify: ['owner'],
  }
}

/**
 * Every `/v1` call, on any region host, is answered here; the app itself is
 * served live. A monitor created through the API joins `monitors`.
 */
async function mockAppwriteApi(
  page: Page,
  {
    created = [],
    monitors = [],
  }: { created?: unknown[]; monitors?: unknown[] } = {},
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

    if (apiPath === '/usage/events' || apiPath === '/usage/gauges') {
      const keys = [...url.searchParams.keys()]
      const dimensioned = keys.some((key) => key.startsWith('dimensions'))
      // Top-N breakdowns have no interval; charts get the hours.
      if (dimensioned && !url.searchParams.has('interval')) {
        const dimensions = [...url.searchParams.entries()]
          .filter(([key]) => key.startsWith('dimensions'))
          .map(([, value]) => value)
        // Resource breakdowns: the function and the site, busiest first.
        if (dimensions.includes('resourceId')) {
          return json(200, {
            metrics: requestedMetrics(url).map((metric) => ({
              metric,
              points: [
                {
                  resourceId: FUNCTION.$id,
                  resourceType: 'function',
                  value: 60,
                },
                { resourceId: SITE.$id, resourceType: 'site', value: 25 },
              ],
            })),
          })
        }
        const dimension = dimensions[0]
        const values = (dimension && BREAKDOWN_VALUES[dimension]) || []
        return json(200, {
          metrics: requestedMetrics(url).map((metric) => ({
            metric,
            points: values.map((value, index) => ({
              [dimension!]: value,
              value: 100 - index * 7,
            })),
          })),
        })
      }
      // Storage splits one gauge by resource type, in megabytes here.
      const resourceTypes = dimensioned ? ['bucket', 'database'] : [undefined]
      return json(200, {
        interval: '1h',
        metrics: requestedMetrics(url).map((metric) => ({
          metric,
          points: resourceTypes.flatMap((resourceType) =>
            hourlyPoints().map((point) =>
              resourceType
                ? { ...point, value: point.value * 1e6, resourceType }
                : point,
            ),
          ),
        })),
      })
    }
    if (apiPath === '/monitors' && request.method() === 'GET')
      return json(200, { total: monitors.length, monitors })
    if (apiPath === `/functions/${FUNCTION.$id}`) return json(200, FUNCTION)
    if (apiPath === '/functions')
      return json(200, { total: 1, functions: [FUNCTION] })
    if (apiPath === '/sites') return json(200, { total: 1, sites: [SITE] })
    if (apiPath === `/sites/${SITE.$id}`) return json(200, SITE)
    if (apiPath === '/proxy/rules')
      return json(200, { total: 1, rules: [SITE_RULE] })
    if (apiPath === `/tablesdb/${DATABASE.$id}`) return json(200, DATABASE)
    if (apiPath === '/tablesdb')
      return json(200, { total: 1, databases: [DATABASE] })
    if (apiPath === '/console/databases' || apiPath === '/postgresql')
      return json(200, { total: 1, databases: [POSTGRES] })
    if (apiPath === `/postgresql/${POSTGRES.$id}`) return json(200, POSTGRES)
    if (apiPath === '/mysql') return json(200, { total: 0, databases: [] })
    if (apiPath.endsWith('/specifications'))
      return json(200, { total: 0, specifications: [] })
    if (apiPath === '/monitors/http' && request.method() === 'POST') {
      const body = request.postDataJSON()
      created.push(body)
      const monitor = {
        ...usageMonitor(
          body.monitorId ?? 'monitor000000000000010',
          body.name,
          '',
          0,
          60,
        ),
        type: 'http',
        rules: [],
        url: body.url,
      }
      monitors.push(monitor)
      return json(201, monitor)
    }
    if (apiPath === '/monitors/usage' && request.method() === 'POST') {
      const body = request.postDataJSON()
      created.push(body)
      const monitor = {
        ...usageMonitor(
          body.monitorId ?? 'monitor000000000000009',
          body.name,
          '',
          0,
          body.window,
        ),
        rules: body.rules,
      }
      monitors.push(monitor)
      return json(201, monitor)
    }
    if (apiPath.startsWith('/monitors/') && request.method() === 'GET') {
      const monitorId = apiPath.split('/')[2]
      const monitor = monitors.find(
        (item) => (item as { $id: string }).$id === monitorId,
      )
      if (monitor) return json(200, monitor)
    }

    if (apiPath === '/account') return json(200, ACCOUNT)
    // GET returns the prefs, PATCH the updated user.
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

/** Pins the console profile, with or without usage monitors. */
async function useProfile(page: Page, alerts: boolean) {
  await page.addInitScript((alerts) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { alerts } }),
    )
  }, alerts)
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: 'disabled' }),
    contentType: 'image/png',
  })
}

/** The number a grip's value reads: `1,300 requests` → 1300. */
async function thresholdOf(grip: Locator): Promise<number> {
  const text = (await grip.getAttribute('aria-valuetext')) ?? ''
  return Number(text.split(' ')[0].replace(/,/g, ''))
}

async function openRequests(page: Page) {
  await page.goto(`/projects/${PROJECT_ID}/usage/requests`, {
    waitUntil: 'domcontentloaded',
  })
  await expect(
    page.getByRole('heading', { name: 'Requests over time', exact: true }),
  ).toBeVisible({ timeout: 30_000 })
}

/** The usage filters the page's URL holds, as their raw query strings. */
function usageFilters(page: Page): string {
  return decodeURIComponent(new URL(page.url()).searchParams.get('query') ?? '')
}

test.describe('usage shortcuts (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
  })

  test('creates a monitor from a drafted threshold', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await openRequests(page)

    // The handle replaces the page's Create monitor button.
    await expect(
      page.getByRole('link', { name: 'Create monitor', exact: true }),
    ).toHaveCount(0)
    const add = page.getByRole('button', { name: 'Add monitor threshold' })
    const grip = page.getByRole('slider', { name: 'Threshold' })
    const card = page.getByRole('group', { name: 'New monitor' })
    const lines = page.locator('.recharts-reference-line')
    await expect(add).toHaveCount(1)
    // Until the chart is hovered, the line and its `+` stay out of sight.
    await expect(add).toHaveCSS('opacity', '0')
    await expect(lines).toHaveCount(0)
    await attachScreenshot(page, 'threshold-hidden')

    await page.locator('.recharts-surface').first().hover()
    await expect(add).toHaveCSS('opacity', '1')
    await expect(lines).toHaveCount(1)
    await attachScreenshot(page, 'threshold-hover')

    // The `+` starts a draft: it turns into a grip and the card shows. Nothing opens.
    await add.click()
    await expect(grip).toBeVisible()
    await expect(card).toContainText('Alert above 1,300 requests per hour')
    await expect(page.getByText('Create monitor', { exact: true })).toHaveCount(
      1,
    )
    await attachScreenshot(page, 'threshold-draft')

    // Cancel drops the draft.
    await card.getByRole('button', { name: 'Cancel' }).click()
    await expect(card).toHaveCount(0)
    await expect(grip).toHaveCount(0)

    // Pressing the `+` and dragging moves the line; releasing opens nothing.
    await page.locator('.recharts-surface').first().hover()
    const box = await add.boundingBox()
    if (!box) throw new Error('The handle has no box')
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x, y - 30, { steps: 6 })
    await attachScreenshot(page, 'threshold-dragging')
    await page.mouse.move(x, y - 60, { steps: 6 })
    await page.mouse.up()
    const dragged = await thresholdOf(grip)
    expect(dragged).toBeGreaterThan(1300)
    await expect(card).toBeVisible()
    await expect(page.getByText('Create monitor', { exact: true })).toHaveCount(
      1,
    )

    // Arrow keys move it by one step of its two significant digits.
    await grip.focus()
    await page.keyboard.press('ArrowDown')
    const nudged = await thresholdOf(grip)
    expect(nudged).toBeLessThan(dragged)
    await expect(card).toContainText(
      `Alert above ${nudged.toLocaleString('en-US')} requests per hour`,
    )

    // Only the card's button opens Create monitor.
    await card.getByRole('button', { name: /^Create monitor above / }).click()
    await expect(card).toHaveCount(0)
    await attachScreenshot(page, 'create-monitor')
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as {
      monitorId?: string
      window?: number
      rules?: unknown
    }
    // One chart bucket is one window: an hour of requests.
    expect(body.window).toBe(3600)
    const rules = JSON.stringify(body.rules)
    expect(rules).toContain('network.requests')
    expect(rules).toContain('greaterThan')
    expect(rules).toContain(String(nudged))

    // The new monitor's page opens.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/${body.monitorId}$`),
    )

    // Back on the chart, the new monitor's line stays from now on.
    await page.goBack()
    await page.mouse.move(0, 0)
    await expect(
      page.getByRole('link', {
        name: new RegExp(`: > ${nudged.toLocaleString('en-US')} requests$`),
      }),
    ).toBeVisible()
  })

  test('keeps the line of a monitor already on the chart', async ({ page }) => {
    await useProfile(page, true)
    await mockAppwriteApi(page, {
      monitors: [
        usageMonitor(
          'monitor000000000000001',
          'Request spike',
          'network.requests',
          1000,
          3600,
        ),
        // Summed over a day, so an hourly chart has no line for it.
        usageMonitor(
          'monitor000000000000002',
          'Daily requests',
          'network.requests',
          20000,
          86400,
        ),
      ],
    })
    await openRequests(page)

    const marker = page.getByRole('link', {
      name: 'Request spike: > 1,000 requests',
    })
    await expect(marker).toBeVisible()
    await expect(
      page.getByRole('link', { name: /^Daily requests/ }),
    ).toHaveCount(0)
    // Its line shows without hovering; the new one waits for the pointer.
    await expect(page.locator('.recharts-reference-line')).toHaveCount(1)
    await attachScreenshot(page, 'standing-monitor')

    await marker.hover()
    await attachScreenshot(page, 'standing-monitor-hover')
    await marker.click()
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/monitor000000000000001$`),
    )
  })

  test('draws a threshold on every chart a monitor can watch', async ({
    page,
  }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    const handles = page.getByRole('button', { name: 'Add monitor threshold' })
    const grip = page.getByRole('slider', { name: 'Threshold' })
    const createFromDraft = async () => {
      await page
        .getByRole('group', { name: 'New monitor' })
        .getByRole('button', { name: /^Create monitor above / })
        .click()
      await page.getByRole('button', { name: 'Create', exact: true }).click()
    }
    const ruleOf = (index: number) =>
      JSON.stringify((created[index] as { rules?: unknown }).rules)

    // Monthly active users, OTP attempts and sign-ups.
    await page.goto(`/projects/${PROJECT_ID}/usage/auth`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByRole('heading', { name: 'Sign-ups', exact: true }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(handles).toHaveCount(3)

    // Reads and writes, and the collections and documents they hold.
    await page.goto(`/projects/${PROJECT_ID}/usage/databases`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByRole('heading', { name: 'Total documents', exact: true }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(handles).toHaveCount(4)

    // Functions and sites add up every resource's storage, which a monitor
    // reads one resource at a time; buckets, databases and image
    // transformations each have a project-wide monitor.
    await page.goto(`/projects/${PROJECT_ID}/usage/storage`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(handles).toHaveCount(3, { timeout: 30_000 })
    await page.locator('.recharts-surface').first().hover()
    await handles.first().click()
    await attachScreenshot(page, 'storage')

    // A byte threshold reaches the form in a byte unit and the API in bytes.
    expect(await grip.getAttribute('aria-valuetext')).toMatch(/ (KB|MB|GB|TB)$/)
    await createFromDraft()
    await expect.poll(() => created.length).toBe(1)
    expect(ruleOf(0)).toContain('files.storage')

    // The bandwidth chart stacks inbound on outbound; its monitor watches both.
    await page.goto(`/projects/${PROJECT_ID}/usage/bandwidth`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(handles).toHaveCount(1, { timeout: 30_000 })
    await page.locator('.recharts-surface').first().hover()
    await handles.first().click()
    await attachScreenshot(page, 'bandwidth')
    await createFromDraft()
    await expect.poll(() => created.length).toBe(2)
    expect(ruleOf(1)).toContain('network.bandwidth')
  })

  test('creates a database monitor from its monitor tab', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(
      `/projects/${PROJECT_ID}/databases/tablesdb/${DATABASE.$id}/monitor`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(
      page.getByRole('heading', { name: 'Read operations', exact: true }),
    ).toBeVisible({ timeout: 30_000 })

    // Reads and writes each watch this database, not the whole project.
    const handles = page.getByRole('button', { name: 'Add monitor threshold' })
    await expect(handles).toHaveCount(2)
    await page.locator('.recharts-surface').first().hover()
    await handles.first().click()
    await attachScreenshot(page, 'database')
    await page
      .getByRole('group', { name: 'New monitor' })
      .getByRole('button', { name: /^Create monitor above / })
      .click()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const rules = JSON.stringify((created[0] as { rules?: unknown }).rules)
    expect(rules).toContain('databases.operations.reads')
    expect(rules).toContain('\\"database\\"')
    expect(rules).toContain(DATABASE.$id)
  })

  test('lets a two-series chart watch either series', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(
      `/projects/${PROJECT_ID}/databases/postgres/${POSTGRES.$id}/monitor`,
      { waitUntil: 'domcontentloaded' },
    )

    // Disk IOPS draws reads and writes; the draft watches reads until switched.
    const chart = page.locator('#postgres-metric-chart-iops')
    await chart.scrollIntoViewIfNeeded({ timeout: 30_000 })
    await chart.locator('.recharts-surface').hover()
    await chart.getByRole('button', { name: 'Add monitor threshold' }).click()
    const card = chart.getByRole('group', { name: 'New monitor' })
    const series = card.getByRole('radiogroup', { name: 'Metric' })
    await expect(series.getByRole('radio', { name: 'Read IOPS' })).toBeChecked()
    await series.getByRole('radio', { name: 'Write IOPS' }).click()
    await expect(
      series.getByRole('radio', { name: 'Write IOPS' }),
    ).toBeChecked()
    await attachScreenshot(page, 'iops')
    await card.getByRole('button', { name: /^Create monitor above / }).click()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    // The monitor watches the instance's write IOPS.
    await expect.poll(() => created.length).toBe(1)
    const rules = JSON.stringify((created[0] as { rules?: unknown }).rules)
    expect(rules).toContain('dedicatedDatabases.iopsWrite')
    expect(rules).toContain('dedicatedDatabase')
    expect(rules).toContain(POSTGRES.$id)
  })

  test('filters and blocks from a breakdown row', async ({ page }) => {
    await useProfile(page, true)
    await mockAppwriteApi(page)
    await openRequests(page)

    // A right-click on a row offers its filters, a copy and a firewall rule.
    const row = page.getByRole('button', { name: /^203\.0\.113\.7 / })
    await row.click({ button: 'right', timeout: 30_000 })
    const menu = page.getByRole('menu')
    await expect(menu.getByRole('menuitem')).toHaveText([
      'Filter by this value',
      'Exclude this value',
      'Copy value',
      'Block this IP',
    ])
    await attachScreenshot(page, 'row-menu')
    await menu.getByRole('menuitem', { name: 'Exclude this value' }).click()
    await expect.poll(() => usageFilters(page)).toContain('notEqual')
    expect(usageFilters(page)).toContain('203.0.113.7')

    // Blocking opens Create firewall rule with the IP as its condition.
    await page
      .getByRole('button', { name: /^198\.51\.100\.23 / })
      .click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Block this IP' }).click()
    await page.waitForURL(/\/firewall\/create/)
    expect(usageFilters(page)).toContain('198.51.100.23')
  })

  test('filters from a row in the Show more drawer', async ({ page }) => {
    await useProfile(page, true)
    await mockAppwriteApi(page)
    await openRequests(page)

    // The row's menu opens over the drawer, not behind it.
    await page
      .getByRole('heading', { name: 'Countries', exact: true })
      .locator('xpath=../..')
      .getByRole('button', { name: 'Show more' })
      .click({ timeout: 30_000 })
    const drawer = page.getByRole('dialog')
    await drawer
      .getByRole('button', { name: /^JP / })
      .click({ button: 'right' })
    await expect(
      page.getByRole('menuitem', { name: 'Allow only this country' }),
    ).toBeVisible()
    await attachScreenshot(page, 'drawer-menu')
    await page.getByRole('menuitem', { name: 'Filter by this value' }).click()

    // The drawer closes onto the filtered page.
    await expect(drawer).toHaveCount(0)
    await expect.poll(() => usageFilters(page)).toContain('JP')
  })

  test('creates a monitor from a resource row', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/usage/compute`, {
      waitUntil: 'domcontentloaded',
    })

    // A function's row on the executions card watches that function's executions.
    await page
      .getByRole('button', { name: /Checkout API|func0000000000000000001/ })
      .first()
      .click({ button: 'right', timeout: 30_000 })
    await page.getByRole('menuitem', { name: 'Create monitor' }).click()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const rules = JSON.stringify((created[0] as { rules?: unknown }).rules)
    expect(rules).toContain('executions')
    expect(rules).toContain('\\"function\\"')
    expect(rules).toContain(FUNCTION.$id)
  })

  test("creates a monitor from a function's menu", async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/functions`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByText('Checkout API', { exact: true })
      .first()
      .click({ button: 'right', timeout: 30_000 })
    await page.getByRole('menuitem', { name: 'Create monitor' }).click()
    // The form opens on the function's executions.
    await expect(page.getByRole('combobox', { name: 'Metric' })).toHaveText(
      'Executions',
    )
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const rules = JSON.stringify((created[0] as { rules?: unknown }).rules)
    expect(rules).toContain('executions')
    expect(rules).toContain(FUNCTION.$id)
  })

  test("creates a monitor from a chart's menu", async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await openRequests(page)

    // A right-click on the plot offers a monitor at the level under the cursor.
    const surface = page.locator('.recharts-surface').first()
    await surface.click({ button: 'right', position: { x: 400, y: 60 } })
    const item = page.getByRole('menuitem', {
      name: /^Create monitor above [\d,]+ requests$/,
    })
    await expect(item).toBeVisible()
    await attachScreenshot(page, 'chart-menu')
    const level = Number(((await item.textContent()) ?? '').replace(/\D/g, ''))
    expect(level).toBeGreaterThan(0)
    await item.click()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const rules = JSON.stringify((created[0] as { rules?: unknown }).rules)
    expect(rules).toContain('network.requests')
    expect(rules).toContain(String(level))
  })

  test("drafts a threshold from a chart's menu", async ({ page }) => {
    await useProfile(page, true)
    await mockAppwriteApi(page)
    await openRequests(page)

    const surface = page.locator('.recharts-surface').first()
    await surface.click({ button: 'right', position: { x: 400, y: 120 } })
    const item = page.getByRole('menuitem', {
      name: /^Create monitor above /,
    })
    const level = Number(((await item.textContent()) ?? '').replace(/\D/g, ''))
    await page.getByRole('menuitem', { name: 'Add threshold here' }).click()

    // The draft starts at the clicked level, ready to drag or create.
    const grip = page.getByRole('slider', { name: 'Threshold' })
    await expect(grip).toBeVisible()
    expect(await thresholdOf(grip)).toBe(level)
    await expect(page.getByRole('group', { name: 'New monitor' })).toBeVisible()
  })

  test('draws no threshold while monitors are off', async ({ page }) => {
    await useProfile(page, false)
    await mockAppwriteApi(page)
    await openRequests(page)

    await expect(page.locator('.recharts-area').first()).toBeVisible()
    await expect(
      page.getByRole('button', { name: 'Add monitor threshold' }),
    ).toHaveCount(0)
  })

  test('creates a basic monitor from a function page', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/functions/${FUNCTION.$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByRole('button', { name: 'Monitor', exact: true })
      .click({ timeout: 30_000 })
    await expect(
      page.getByText('Create a monitor for this function'),
    ).toBeVisible()
    // Sites add an uptime check; functions do not.
    await expect(page.getByRole('menuitem', { name: /Uptime/ })).toHaveCount(0)
    await attachScreenshot(page, 'function-menu')

    await page.getByRole('menuitem', { name: /Execution spike/ }).click()
    await expect(
      page.getByText('Create monitor', { exact: true }),
    ).toBeVisible()
    await attachScreenshot(page, 'function-create')
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as {
      monitorId?: string
      name?: string
      window?: number
      rules?: unknown
    }
    expect(body.name).toBe('Execution spike · Checkout API')
    expect(body.window).toBe(3600)
    const rules = JSON.stringify(body.rules)
    expect(rules).toContain('executions')
    expect(rules).toContain('function')
    expect(rules).toContain(FUNCTION.$id)

    // The new monitor's page opens.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/${body.monitorId}$`),
    )
    await expect(
      page.getByText('Execution spike · Checkout API').first(),
    ).toBeVisible()
  })

  test('creates an uptime check from a site page', async ({ page }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE.$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByRole('button', { name: 'Monitor', exact: true })
      .click({ timeout: 30_000 })
    await expect(page.getByText('Create a monitor for this site')).toBeVisible()
    const uptime = page.getByRole('menuitem', { name: /Uptime/ })
    await expect(uptime).toContainText('Checks the site responds every minute.')
    await attachScreenshot(page, 'site-menu')

    await uptime.click()
    // The check requests the site's own domain.
    await expect(
      page.locator('input[value="https://storefront.appwrite.network"]'),
    ).toBeVisible()
    await attachScreenshot(page, 'site-create')
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as {
      monitorId?: string
      name?: string
      url?: string
    }
    expect(body.name).toBe('Uptime · Storefront')
    expect(body.url).toBe('https://storefront.appwrite.network')

    // The new monitor's page opens.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/${body.monitorId}$`),
    )
    await expect(page.getByText('Uptime · Storefront').first()).toBeVisible()
    await attachScreenshot(page, 'site-created')
  })

  test('offers no Monitor menu while monitors are off', async ({ page }) => {
    await useProfile(page, false)
    await mockAppwriteApi(page)
    await page.goto(`/projects/${PROJECT_ID}/functions/${FUNCTION.$id}`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(page.getByText(FUNCTION.name).first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('button', { name: 'Monitor', exact: true }),
    ).toHaveCount(0)
  })
})

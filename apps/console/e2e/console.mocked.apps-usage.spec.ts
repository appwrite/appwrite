import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * App installs are stored per app, one row per app and bucket, for users who
 * authorized the app and organizations that installed it. The charts add both
 * across apps, and an app's drawer reads only that app.
 *
 * The Appwrite API is mocked at the network layer and the real console pages
 * are asserted.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'
const HOUR = 3_600_000
const DAY = 24 * HOUR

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
  prefs: {},
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Docs',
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
  name: 'Acme Docs',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
  oAuth2ServerEnabled: true,
  services: ['account', 'project', 'teams', 'users'].map(($id) => ({
    $id,
    enabled: true,
  })) as Models.Project['services'],
  authMethods: [],
} satisfies Partial<Models.Project> & { oAuth2ServerEnabled: boolean }

const SCOPES = [
  'projects.read',
  'projects.write',
  'users.read',
  'users.write',
  'teams.read',
  'teams.write',
  'apps.read',
  'apps.write',
  'billing.read',
  'usage.read',
]

const APP = {
  $id: 'app00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme CLI',
  description: '',
  logo: '',
  type: 'public',
  redirectUris: ['https://acme.dev/callback'],
  scopes: [],
  installationScopes: [],
  enabled: true,
  deviceFlow: false,
  labels: [],
  installs: 0,
}

/** Users and organizations each app has in every bucket. */
type AppInstalls = { id: string; users: number; installations: number }

type GaugeRequest = {
  metrics: string[]
  startAt: string
  endAt: string
  orderDir: string | undefined
  resourceIds: string[]
  /** Bucket times the response held. */
  times: string[]
}

type MockOptions = {
  /** Scales the current bucket, so a stale chart shows. */
  newestFactor?: number
  /** From the n-th apps.users read on, every gauge read answers 429. */
  failFrom?: number
}

/**
 * Answers listGauges the way the API does: one row per app and bucket, in
 * `orderDir` time order, at most `limit` rows across every requested metric.
 */
function gaugeRows(
  url: URL,
  apps: readonly AppInstalls[],
  newestFactor: number,
) {
  const param = (name: string) =>
    [...url.searchParams.entries()]
      .filter(([key]) => key === name || key.startsWith(`${name}[`))
      .map(([, value]) => value)
  const metrics = param('metrics')
  const interval = param('interval')[0] ?? '1h'
  const step = interval === '1d' ? DAY : HOUR
  const limit = Number(param('limit')[0] ?? 5000)
  const newest = Math.floor(Date.now() / step) * step
  const resourceIds = param('queries')
    .map(
      (query) => JSON.parse(query) as { attribute: string; values: string[] },
    )
    .filter((query) => query.attribute === 'resourceId')
    .flatMap((query) => query.values)
  const scoped = resourceIds.length
    ? apps.filter((app) => resourceIds.includes(app.id))
    : apps

  const first = Math.floor(Date.parse(param('startAt')[0]!) / step) * step
  const last = Math.floor(Date.parse(param('endAt')[0]!) / step) * step
  const times: number[] = []
  for (let time = first; time <= last; time += step) times.push(time)
  if (param('orderDir')[0] === 'desc') times.reverse()

  const rows: { metric: string; point: Record<string, unknown> }[] = []
  for (const time of times) {
    const factor = time === newest ? newestFactor : 1
    for (const metric of metrics) {
      const iso = new Date(time).toISOString()
      if (metric === 'apps') {
        rows.push({ metric, point: { time: iso, value: apps.length } })
        continue
      }
      for (const app of scoped) {
        rows.push({
          metric,
          point: {
            time: iso,
            value:
              (metric === 'apps.users' ? app.users : app.installations) *
              factor,
            resourceType: 'app',
            resourceId: app.id,
          },
        })
      }
    }
  }
  const page = rows.slice(0, limit)

  return {
    request: {
      metrics,
      startAt: param('startAt')[0]!,
      endAt: param('endAt')[0]!,
      orderDir: param('orderDir')[0],
      resourceIds,
      times: [...new Set(page.map((row) => String(row.point.time)))],
    } satisfies GaugeRequest,
    body: {
      interval,
      metrics: metrics.map((metric) => ({
        metric,
        points: page
          .filter((row) => row.metric === metric)
          .map((row) => row.point),
      })),
    },
  }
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

/** Every `/v1` call, on any region host, is answered here; the app itself is served live. */
async function mockAppwriteApi(
  page: Page,
  apps: readonly AppInstalls[],
  { newestFactor = 1, failFrom }: MockOptions = {},
) {
  const gaugeRequests: GaugeRequest[] = []
  let userReads = 0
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

    if (apiPath === '/usage/gauges') {
      const gauges = gaugeRows(url, apps, newestFactor)
      gaugeRequests.push(gauges.request)
      if (gauges.request.metrics.includes('apps.users')) userReads++
      if (failFrom && userReads >= failFrom) {
        return json(429, {
          message: 'Rate limit for the current endpoint has been exceeded.',
          code: 429,
          type: 'general_rate_limit_exceeded',
          version: '',
        })
      }
      return json(200, gauges.body)
    }
    if (apiPath === '/usage/events')
      return json(200, { interval: '1h', metrics: [] })

    if (apiPath === '/apps') return json(200, { total: 1, apps: [APP] })
    if (apiPath === `/apps/${APP.$id}`) return json(200, APP)
    if (apiPath.startsWith(`/apps/${APP.$id}/`))
      return json(200, {
        total: 0,
        keys: [],
        secrets: [],
        installations: [],
      })
    if (apiPath === '/apps/scopes' || apiPath === '/apps/installation-scopes')
      return json(200, { total: 0, scopes: [] })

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
    if (apiPath === '/locale')
      return json(200, {
        ip: '203.0.113.10',
        countryCode: 'DE',
        country: 'Germany',
        continentCode: 'EU',
        continent: 'Europe',
        eu: true,
        currency: 'EUR',
      })
    if (apiPath === '/locale/codes')
      return json(200, { total: 0, localeCodes: [] })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, { roles: ['owner'], scopes: SCOPES })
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

  return gaugeRequests
}

/** Pins the console profile, so the spec never relies on the endpoint's. */
async function useProfile(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: {} }),
    )
  })
}

/** The card header: its title, total and unit. */
function cardHeader(
  scope: Page | ReturnType<Page['getByRole']>,
  title: string,
) {
  return scope
    .getByRole('heading', { name: title, exact: true, level: 3 })
    .locator('xpath=..')
}

function apps(count: number): AppInstalls[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `app${String(index + 1).padStart(20, '0')}`,
    users: 1,
    installations: 2,
  }))
}

test.describe('apps usage (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
  })

  test('adds users and organizations across apps', async ({ page }) => {
    await mockAppwriteApi(page, [
      { id: 'app00000000000000000001', users: 40, installations: 2 },
      { id: 'app00000000000000000002', users: 7, installations: 1 },
    ])
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(cardHeader(page, 'Installs')).toContainText(/^Installs50\D/, {
      timeout: 30_000,
    })
    await expect(cardHeader(page, 'Apps')).toContainText(/^Apps2\D/)
  })

  test('keeps the newest hour past the row limit', async ({ page }) => {
    // 210 apps over a day of hourly buckets is more than one 5,000-row page.
    const gaugeRequests = await mockAppwriteApi(page, apps(210))
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(cardHeader(page, 'Installs')).toContainText(/^Installs630\D/, {
      timeout: 30_000,
    })
    const endAts = gaugeRequests
      .filter((request) => request.metrics.includes('apps.users'))
      .map((request) => Date.parse(request.endAt))
    expect(new Set(endAts).size).toBeGreaterThan(1)
  })

  test('reads every hour when a day needs many pages', async ({ page }) => {
    // 2,000 apps fit two hourly buckets per page, so a day takes a dozen
    // reads. The newest hour doubles, so a stale value would read 6K.
    const gaugeRequests = await mockAppwriteApi(page, apps(2000), {
      newestFactor: 2,
    })
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(cardHeader(page, 'Installs')).toContainText(/^Installs12K\D/, {
      timeout: 30_000,
    })
    // Only the current day's reads: the previous day's newest hour is the
    // same bucket as the current day's oldest.
    const users = gaugeRequests.filter((request) =>
      request.metrics.includes('apps.users'),
    )
    const current = users.filter(
      (request) => request.startAt === users[0]!.startAt,
    )
    const firstHour = new Date(
      Math.floor(Date.parse(users[0]!.startAt) / HOUR) * HOUR,
    ).toISOString()
    expect(current.some((request) => request.times.includes(firstHour))).toBe(
      true,
    )
  })

  test('reads the previous day as one page', async ({ page }) => {
    // The previous day is all factor 1, so the change shows only if its
    // newest hour came back whole from that one page.
    const gaugeRequests = await mockAppwriteApi(page, apps(2000), {
      newestFactor: 2,
    })
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(cardHeader(page, 'Installs')).toContainText(
      /^Installs12K\D.*\+100%/,
      { timeout: 30_000 },
    )
    const users = gaugeRequests.filter((request) =>
      request.metrics.includes('apps.users'),
    )
    const previous = users.filter(
      (request) => Date.parse(request.endAt) <= Date.parse(users[0]!.startAt),
    )
    expect(previous).toHaveLength(1)
    expect(previous[0]!.orderDir).toBe('desc')
  })

  test('shows too much data when a chart needs more reads than it may send', async ({
    page,
  }) => {
    // 4,000 apps leave one whole hour per page, so a day needs 24 reads.
    const gaugeRequests = await mockAppwriteApi(page, apps(4000))
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Too much data for this interval')).toBeVisible(
      {
        timeout: 30_000,
      },
    )
    await expect(
      page.getByText('Choose a coarser interval or a shorter date range.'),
    ).toBeVisible()
    await expect(page.getByRole('button', { name: 'Try again' })).toHaveCount(0)
    for (const metric of ['apps.users', 'apps.installations']) {
      expect(
        gaugeRequests.filter((request) => request.metrics.includes(metric)),
      ).toHaveLength(1)
    }
  })

  test('refuses an hour with more rows than one read returns', async ({
    page,
  }) => {
    const gaugeRequests = await mockAppwriteApi(page, apps(6000))
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Too many resources to chart')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByRole('button', { name: 'Try again' })).toHaveCount(0)
    // No partial sum: the card keeps its empty total.
    await expect(cardHeader(page, 'Installs')).toContainText(/^Installs0\D/)
    expect(
      gaugeRequests.filter((request) => request.metrics.includes('apps.users')),
    ).toHaveLength(1)
  })

  test('stops reading after a rate limit', async ({ page }) => {
    // Without the limit this chart takes 13 users reads.
    const gaugeRequests = await mockAppwriteApi(page, apps(2000), {
      failFrom: 3,
    })
    await page.goto(`/projects/${PROJECT_ID}/usage/apps`, {
      waitUntil: 'domcontentloaded',
    })

    // The limit is per project, so the Apps count read after it fails too.
    await expect(page.getByText('Too many usage requests').first()).toBeVisible(
      { timeout: 30_000 },
    )
    await expect(
      page.getByRole('button', { name: 'Try again' }).first(),
    ).toBeVisible()
    // The failing read and the reads already in flight, never the queue.
    expect(
      gaugeRequests.filter((request) => request.metrics.includes('apps.users'))
        .length,
    ).toBeLessThanOrEqual(2 + 4)
  })

  test("shows only its own app's installs in the app drawer", async ({
    page,
  }) => {
    const gaugeRequests = await mockAppwriteApi(page, [
      { id: APP.$id, users: 5, installations: 3 },
      { id: 'app00000000000000000002', users: 100, installations: 100 },
    ])
    await page.goto(
      `/projects/${PROJECT_ID}/auth/oauth2-server/apps?appId=${APP.$id}`,
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog')
    await expect(cardHeader(drawer, 'Installs')).toContainText(/^Installs8\D/, {
      timeout: 30_000,
    })
    const installRequests = gaugeRequests.filter(
      (request) =>
        request.metrics.includes('apps.users') ||
        request.metrics.includes('apps.installations'),
    )
    expect(installRequests.length).toBeGreaterThan(0)
    for (const request of installRequests) {
      expect(request.resourceIds).toEqual([APP.$id])
    }
  })
})

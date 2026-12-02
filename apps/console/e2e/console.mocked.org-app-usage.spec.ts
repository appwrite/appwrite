import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * A marketplace app's installs card: organizations that installed the app
 * plus users who authorized it, read from the app's usage endpoint.
 *
 * The Appwrite API is mocked at the network layer and the real console page
 * is asserted.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'
const DAY = 24 * 3_600_000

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

const SCOPES = [
  'projects.read',
  'projects.write',
  'teams.read',
  'teams.write',
  'apps.read',
  'apps.write',
  'billing.read',
]

const APP = {
  $id: 'app00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme CLI',
  teamId: ORGANIZATION.$id,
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

type UsageResponse =
  | { status: 200; body: Models.UsageApp }
  | { status: number; body: Record<string, unknown> }

function usage(installationsTotal: number, usersTotal: number) {
  const metrics = (value: number) =>
    Array.from({ length: 30 }, (_, index) => ({
      value,
      date: new Date(Date.parse(NOW) - (29 - index) * DAY).toISOString(),
    }))
  return {
    status: 200,
    body: {
      range: '30d',
      installationsTotal,
      usersTotal,
      installations: metrics(installationsTotal),
      users: metrics(usersTotal),
    },
  } satisfies UsageResponse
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

/**
 * Every `/v1` call, on any region host, is answered here; the app itself is
 * served live. Returns the `range` of each usage read.
 */
async function mockAppwriteApi(page: Page, response: UsageResponse) {
  const ranges: string[] = []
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

    if (apiPath === `/apps/${APP.$id}/usage`) {
      ranges.push(url.searchParams.get('range') ?? '')
      return json(response.status, response.body)
    }
    if (apiPath === `/apps/${APP.$id}`) return json(200, APP)
    if (apiPath.startsWith(`/apps/${APP.$id}/`))
      return json(200, {
        total: 0,
        keys: [],
        secrets: [],
        installations: [],
      })
    if (apiPath === '/apps') return json(200, { total: 1, apps: [APP] })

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
    if (apiPath === `/organizations/${ORGANIZATION.$id}/roles`)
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
      return json(200, { total: 0, projects: [] })

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return ranges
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
function cardHeader(page: Page) {
  return page
    .getByRole('heading', { name: 'Installs', exact: true, level: 3 })
    .locator('xpath=..')
}

const APP_PATH = `/organizations/${ORGANIZATION.$id}/apps/${APP.$id}`

test.describe('organization app usage (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
  })

  test('adds organizations and users into one total', async ({ page }) => {
    await mockAppwriteApi(page, usage(3, 40))
    await page.goto(APP_PATH, { waitUntil: 'domcontentloaded' })

    await expect(cardHeader(page)).toContainText(/^Installs43\D/, {
      timeout: 30_000,
    })
    await expect(page.locator('.recharts-area').first()).toBeVisible()
  })

  test('reads the chosen range', async ({ page }) => {
    const ranges = await mockAppwriteApi(page, usage(3, 40))
    await page.goto(APP_PATH, { waitUntil: 'domcontentloaded' })
    await expect(cardHeader(page)).toContainText(/^Installs43\D/, {
      timeout: 30_000,
    })

    await page.getByRole('radio', { name: '90d' }).click()
    await expect.poll(() => ranges.at(-1)).toBe('90d')
    await page.getByRole('radio', { name: '24h' }).click()
    await expect.poll(() => ranges.at(-1)).toBe('24h')
  })

  test('explains the region without a retry', async ({ page }) => {
    await mockAppwriteApi(page, {
      status: 400,
      body: {
        message: 'App usage is not available in this region.',
        code: 400,
        type: 'app_usage_region_unsupported',
        version: '1.0',
      },
    })
    await page.goto(APP_PATH, { waitUntil: 'domcontentloaded' })

    await expect(
      page.getByText("Installs aren't available in this region"),
    ).toBeVisible({ timeout: 30_000 })
    await expect(
      page.getByText('App usage is only available in the Frankfurt region.'),
    ).toBeVisible()
    await expect(page.getByRole('button', { name: 'Try again' })).toHaveCount(0)
  })
})

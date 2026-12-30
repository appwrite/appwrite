import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/** The sidebar's AI item, which also reads "New" for a while after launch. */
const AI_NAV_NAME = /^AI( New)?$/

/**
 * The AI usage category shows only for an organization whose plan has the AI
 * service (`supportsAI`). It charts `ai.cost` in dollars, with the average per
 * request, `ai.requests` and the two `ai.tokens.*` metrics, shows the share of input tokens read from the prompt cache
 * (`ai.tokens.input.cached`, part of the input), and splits requests by the
 * HTTP status they ended with and by model, which the events carry as their
 * resource ID.
 *
 * The Appwrite API is mocked at the network layer and the real console pages
 * are asserted.
 */

const NOW = '2026-12-02T09:30:00.000+00:00'
const HOUR = 3_600_000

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
  name: 'Acme Support',
  billingPlan: 'official-tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PLAN = {
  $id: ORGANIZATION.billingPlan,
  name: 'Core',
  usageLogs: 30,
} satisfies Partial<Models.BillingPlan>

const PROJECT_ID = 'proj0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Help Desk',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
} satisfies Partial<Models.Project>

const SCOPES = ['projects.read', 'projects.write', 'billing.read', 'usage.read']

/** What each metric adds up to in the selected period. */
const TOTALS: Record<string, number> = {
  // In billionths of a dollar.
  'ai.cost': 12_345_600_000,
  'ai.requests': 1200,
  'ai.tokens.input': 3_400_000,
  'ai.tokens.input.cached': 1_360_000,
  'ai.tokens.output': 612_000,
}

/** AI requests by the HTTP status they ended with. */
const STATUSES = [
  { status: '200', value: 1100 },
  { status: '429', value: 96 },
  { status: '503', value: 4 },
]

/** AI requests by the model they asked for. */
const MODELS = [
  { resourceId: 'appwrite/ergo-1.0', value: 820 },
  { resourceId: 'appwrite/ergo-1.0-mini', value: 380 },
  { resourceId: 'openai/gpt-6.1-terra', value: 240 },
]

/** What each model cost. The last one is a project's own, which has no cost. */
const COSTS = [
  { resourceId: 'appwrite/ergo-1.0', value: 11_931_000_000 },
  { resourceId: 'appwrite/ergo-1.0-mini', value: 414_600_000 },
]

type EventsRequest = {
  metrics: string[]
  dimensions: string[]
  /** `attribute=value` for every `equal` query sent. */
  filters: string[]
  limit: number
}

/** Answers listEvents: a series when an interval is asked for, groups otherwise. */
function eventsResponse(url: URL) {
  const param = (name: string) =>
    [...url.searchParams.entries()]
      .filter(([key]) => key === name || key.startsWith(`${name}[`))
      .map(([, value]) => value)
  const metrics = param('metrics')
  const dimensions = param('dimensions')
  const interval = param('interval')[0]
  const filters = param('queries')
    .map(
      (query) =>
        JSON.parse(query) as {
          method: string
          attribute: string
          values: string[]
        },
    )
    .filter((query) => query.method === 'equal')
    .map((query) => `${query.attribute}=${query.values.join(',')}`)

  // The selected period ends now; the one it is compared with ended earlier
  // and saw nothing.
  const end = Date.parse(param('endAt')[0]!)
  const current = end > Date.now() - HOUR
  const time = new Date(Math.min(end, Date.now())).toISOString()

  const points = (metric: string): Record<string, unknown>[] => {
    if (interval) {
      return current ? [{ time, value: TOTALS[metric] ?? 0 }] : []
    }
    if (metric === 'ai.cost') {
      return COSTS.map((model) => ({ ...model, resourceType: 'aiModels' }))
    }
    if (metric !== 'ai.requests') return []
    if (dimensions.includes('status')) return STATUSES
    if (dimensions.includes('resourceId')) {
      return MODELS.map((model) => ({ ...model, resourceType: 'aiModels' }))
    }
    return []
  }

  return {
    request: {
      metrics,
      dimensions,
      filters,
      limit: Number(url.searchParams.get('limit')),
    } satisfies EventsRequest,
    body: {
      interval: interval ?? '1h',
      metrics: metrics.map((metric) => ({ metric, points: points(metric) })),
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
async function mockAppwriteApi(page: Page, plan: Partial<Models.BillingPlan>) {
  const eventsRequests: EventsRequest[] = []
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

    if (apiPath === '/usage/events') {
      const events = eventsResponse(url)
      eventsRequests.push(events.request)
      return json(200, events.body)
    }
    if (apiPath === '/usage/gauges')
      return json(200, { interval: '1h', metrics: [] })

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
    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`)
      return json(200, plan)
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

  return eventsRequests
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
function cardHeader(page: Page, title: string) {
  return page
    .getByRole('heading', { name: title, exact: true, level: 3 })
    .locator('xpath=..')
}

/** A breakdown row: its label and value. */
/** A breakdown row: a click on it filters the page by its value. */
function breakdownRow(page: Page, label: string) {
  return page.getByTitle(`Filter by ${label}`, { exact: true }).first()
}

function aiNavLink(page: Page) {
  return page.locator('aside').getByRole('link', { name: AI_NAV_NAME })
}

test.describe('AI usage (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
  })

  test('shows spend, requests, tokens and their breakdowns on a plan with AI', async ({
    page,
  }) => {
    const eventsRequests = await mockAppwriteApi(page, {
      ...PLAN,
      supportsAI: true,
    } as Partial<Models.BillingPlan>)
    await page.goto(`/projects/${PROJECT_ID}/usage/ai`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(cardHeader(page, 'Spend')).toContainText(/^Spend\$12\.35\D/, {
      timeout: 30_000,
    })
    // Over the 1,200 requests of the models with a cost, not the project's own.
    await expect(cardHeader(page, 'Spend').locator('xpath=..')).toContainText(
      'Average per request$0.0103',
    )
    await expect(
      page.getByRole('heading', { name: 'Spend by model', level: 3 }),
    ).toBeVisible()
    await expect(breakdownRow(page, 'appwrite/ergo-1.0')).toContainText(
      '$11.93',
    )
    await expect(breakdownRow(page, 'appwrite/ergo-1.0-mini')).toContainText(
      '$0.415',
    )

    await expect(cardHeader(page, 'Requests')).toContainText(/^Requests1\.2K\D/)
    await expect(cardHeader(page, 'Input tokens')).toContainText(
      /^Input tokens3\.4M\D/,
    )
    await expect(cardHeader(page, 'Output tokens')).toContainText(
      /^Output tokens612K\D/,
    )
    // The cached part of the input, next to it: a share and a count.
    await expect(
      cardHeader(page, 'Input tokens').locator('xpath=..'),
    ).toContainText('Cached40%1.4M tokens')
    await expect(aiNavLink(page)).toBeVisible()

    await expect(
      page.getByRole('heading', { name: 'Requests by status', level: 3 }),
    ).toBeVisible()
    await expect(breakdownRow(page, '200')).toContainText('1.1K')
    await expect(breakdownRow(page, '429')).toContainText('96')
    await expect(breakdownRow(page, '503')).toContainText('4')

    await expect(
      page.getByRole('heading', { name: 'Requests by model', level: 3 }),
    ).toBeVisible()
    const byModelCard = page
      .getByRole('heading', { name: 'Requests by model', level: 3 })
      .locator('xpath=ancestor::*[.//*[@title]][1]')
    await expect(
      byModelCard.getByTitle('Filter by appwrite/ergo-1.0', { exact: true }),
    ).toContainText('820')
    await expect(
      byModelCard.getByTitle('Filter by openai/gpt-6.1-terra', { exact: true }),
    ).toContainText('240')

    // Models are read as the resource IDs of AI model events.
    const byModel = eventsRequests.filter((request) =>
      request.dimensions.includes('resourceId'),
    )
    expect(byModel.length).toBeGreaterThan(0)
    for (const request of byModel) {
      expect([['ai.requests'], ['ai.cost']]).toContainEqual(request.metrics)
      expect(request.filters).toEqual(['resourceType=aiModels'])
      // Every model, not the top ones: the average matches cost to requests.
      expect(request.limit).toBe(5000)
    }

    // A click on a model filters the page by it.
    await breakdownRow(page, 'appwrite/ergo-1.0').click()
    await expect(page).toHaveURL(/[?&]query=/)
    await expect
      .poll(() =>
        eventsRequests.some((request) =>
          request.filters.includes('resourceId=appwrite/ergo-1.0'),
        ),
      )
      .toBe(true)
  })

  for (const [name, plan] of [
    ['a plan without AI', { ...PLAN, supportsAI: false }],
    ['a plan from a Cloud without the flag', PLAN],
  ] as const) {
    test(`hides AI usage on ${name}`, async ({ page }) => {
      const eventsRequests = await mockAppwriteApi(
        page,
        plan as Partial<Models.BillingPlan>,
      )
      await page.goto(`/projects/${PROJECT_ID}/usage/ai`, {
        waitUntil: 'domcontentloaded',
      })

      // The direct link lands on the default category.
      await expect(page).toHaveURL(
        new RegExp(`/projects/${PROJECT_ID}/usage/requests`),
        { timeout: 30_000 },
      )
      await expect(
        page.locator('aside').getByRole('link', { name: 'Requests' }),
      ).toBeVisible()
      await expect(aiNavLink(page)).toHaveCount(0)
      expect(
        eventsRequests.filter((request) =>
          request.metrics.some((metric) => metric.startsWith('ai.')),
        ),
      ).toHaveLength(0)
    })
  }
})

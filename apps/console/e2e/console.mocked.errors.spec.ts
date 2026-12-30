import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Errors: the issues list, an issue's page and its actions. The Appwrite API
 * is mocked at the network layer and the real console pages are asserted.
 */

const HOUR = 3_600_000
const DAY = 24 * HOUR
const NOW = Date.now()
const ago = (milliseconds: number) => new Date(NOW - milliseconds).toISOString()

const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'errors.read',
  'errors.write',
] as Models.Roles['scopes']
const READER_SCOPES = ['projects.read', 'errors.read'] as Models.Roles['scopes']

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

function issue(id: string, title: string, extra: Record<string, unknown> = {}) {
  return {
    $id: id,
    $createdAt: ago(10 * DAY),
    $updatedAt: ago(HOUR),
    title,
    culprit: 'src/checkout.ts in submitOrder',
    level: 'error',
    platform: 'javascript',
    status: 'unresolved',
    substatus: 'ongoing',
    fingerprint: id,
    resolvedAt: null,
    resolvedInRelease: '',
    assigneeId: '',
    notes: '',
    ignoreUntil: null,
    ignoreCount: 0,
    resourceType: '',
    resourceId: '',
    count: 128,
    userCount: 17,
    firstSeen: ago(10 * DAY),
    lastSeen: ago(HOUR),
    firstRelease: '1.2.0',
    lastRelease: '1.4.0',
    environments: ['production'],
    ...extra,
  }
}

const ISSUES = [
  issue(
    'issue0000000000000000001',
    "TypeError: Cannot read properties of undefined (reading 'total')",
  ),
  issue(
    'issue0000000000000000002',
    'RangeError: Maximum call stack size exceeded',
    {
      level: 'fatal',
      substatus: 'new',
      count: 4,
      userCount: 2,
    },
  ),
]

const EVENT = {
  $id: 'event000000000000000001',
  issueId: ISSUES[0].$id,
  time: ago(HOUR),
  level: 'error',
  type: 'TypeError',
  message: "Cannot read properties of undefined (reading 'total')",
  culprit: ISSUES[0].culprit,
  transaction: 'POST /checkout',
  handled: false,
  mechanism: 'onunhandledrejection',
  platform: 'javascript',
  sdk: 'appwrite.javascript',
  sdkVersion: '1.0.0',
  environment: 'production',
  release: '1.4.0',
  deploymentId: '',
  resourceType: '',
  resourceId: '',
  executionId: '',
  userId: 'user42',
  userEmail: 'ada@example.com',
  ip: '',
  country: 'DE',
  os: 'macOS',
  osVersion: '15.2',
  browser: 'Chrome',
  browserVersion: '131',
  device: '',
  appVersion: '',
  tags: { region: 'eu-central' },
  exception: [
    {
      type: 'TypeError',
      value: "Cannot read properties of undefined (reading 'total')",
      module: '',
      mechanism: { type: 'onunhandledrejection', handled: false },
      stacktrace: {
        frames: [
          {
            filename: 'node_modules/react-dom/client.js',
            function: 'commitRoot',
            lineno: 1200,
            in_app: false,
          },
          {
            filename: 'src/checkout.ts',
            function: 'submitOrder',
            lineno: 42,
            colno: 18,
            in_app: true,
            context_line: '  const total = cart.summary.total',
            pre_context: ['export function submitOrder(cart) {'],
            post_context: ['  return pay(total)'],
          },
        ],
      },
    },
  ],
  breadcrumbs: [
    {
      timestamp: ago(HOUR + 5_000),
      type: 'navigation',
      category: 'navigation',
      level: 'info',
      message: '/cart -> /checkout',
      data: {},
    },
  ],
  request: { url: 'https://shop.example.com/checkout', method: 'POST' },
  contexts: {},
  extra: {},
}

const TAGS = [
  { key: 'browser', total: 120 },
  { key: 'region', total: 64 },
]

const TAG_VALUES = [
  { value: 'Chrome', count: 90, firstSeen: ago(10 * DAY), lastSeen: ago(HOUR) },
  { value: 'Safari', count: 30, firstSeen: ago(8 * DAY), lastSeen: ago(DAY) },
]

const USAGE = {
  total: 132,
  series: Array.from({ length: 24 }, (_, index) => ({
    date: ago((23 - index) * HOUR),
    value: index % 5,
  })),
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

type Calls = {
  updates: Record<string, unknown>[]
  listUrls: URL[]
  releases: Record<string, unknown>[]
}

/** Every `/v1` call, on any host, is answered here; the app itself is served live. */
async function mockAppwriteApi(
  page: Page,
  {
    scopes,
    issues,
    releases,
  }: {
    scopes: Models.Roles['scopes']
    issues: unknown[]
    releases: Record<string, unknown>[]
  },
): Promise<Calls> {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
  const calls: Calls = { updates: [], listUrls: [], releases: [] }
  const stored = new Map(
    (issues as { $id: string }[]).map((item) => [item.$id, item]),
  )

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

    const [, service, resource, issueId, child, childId] = apiPath.split('/')
    if (service === 'errors') {
      if (resource === 'usage') return json(200, USAGE)
      if (resource === 'releases' && request.method() === 'POST') {
        const input = request.postDataJSON() as Record<string, unknown>
        calls.releases.push(input)
        const release = {
          $id: input.releaseId,
          $createdAt: ago(0),
          $updatedAt: ago(0),
          environment: '',
          deploymentId: '',
          commit: '',
          url: '',
          dateReleased: ago(0),
          ordinal: releases.length + 1,
          status: 'active',
          notes: '',
          ...input,
        }
        releases.unshift(release)
        return json(201, release)
      }
      if (resource === 'releases')
        return json(200, { total: releases.length, releases })
      if (resource === 'issues' && !issueId) {
        calls.listUrls.push(url)
        const list = [...stored.values()]
        return json(200, { total: list.length, issues: list })
      }
      const found = issueId ? stored.get(issueId) : undefined
      if (resource === 'issues' && found) {
        if (child === 'events' && childId) return json(200, EVENT)
        if (child === 'events') return json(200, { total: 1, events: [EVENT] })
        if (child === 'tags' && childId)
          return json(200, { total: TAG_VALUES.length, values: TAG_VALUES })
        if (child === 'tags')
          return json(200, { total: TAGS.length, tags: TAGS })
        if (request.method() === 'PATCH') {
          const changes = request.postDataJSON() as Record<string, unknown>
          calls.updates.push(changes)
          const updated = { ...found, ...changes }
          stored.set(issueId, updated)
          return json(200, updated)
        }
        return json(200, found)
      }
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
      return json(200, { roles: ['developer'], scopes })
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
  return calls
}

async function setup(
  page: Page,
  options: {
    scopes?: Models.Roles['scopes']
    issues?: unknown[]
    releases?: Record<string, unknown>[]
    errors?: boolean
  } = {},
) {
  // The section is behind the debug menu's `errors` flag; tests switch it on unless told not to.
  await page.addInitScript((errors) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { errors } }),
    )
    window.localStorage.setItem('debug:showConstruction', 'false')
  }, options.errors ?? true)
  return await mockAppwriteApi(page, {
    scopes: options.scopes ?? OWNER_SCOPES,
    issues: options.issues ?? ISSUES,
    releases: options.releases ?? [],
  })
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: 'disabled', fullPage: true }),
    contentType: 'image/png',
  })
}

test.describe('errors (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1100 })
  })

  test('stays hidden while its flag is off', async ({ page }) => {
    await setup(page, { errors: false })
    await page.goto(`/projects/${PROJECT_ID}/errors`, {
      waitUntil: 'domcontentloaded',
    })

    // A direct link lands on the project, whose sidebar has no Errors item.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/(overview)?(\\?.*)?$`),
      { timeout: 30_000 },
    )
    await expect(page.getByRole('link', { name: 'Monitors' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Errors' })).toHaveCount(0)
  })

  test('lists the issues and sends the environment on its own', async ({
    page,
  }) => {
    const calls = await setup(page)
    await page.goto(
      // The app keeps its filter keys URI-encoded, and the link encodes them again.
      `/projects/${PROJECT_ID}/errors?query=${encodeURIComponent(
        encodeURIComponent(
          JSON.stringify([{ c: 'environment', o: 'equal', v: 'production' }]),
        ),
      )}`,
      { waitUntil: 'domcontentloaded' },
    )

    await expect(page.getByText(ISSUES[0].title)).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByText(ISSUES[1].title)).toBeVisible()
    const last = calls.listUrls.at(-1)!
    expect(last.searchParams.get('environment')).toBe('production')
    expect(
      last.searchParams
        .getAll('queries[]')
        .some((query) => query.includes('environment')),
    ).toBe(false)
    await attachScreenshot(page, 'issues')
  })

  test('says when there are no unresolved issues', async ({ page }) => {
    await setup(page, { issues: [] })
    await page.goto(`/projects/${PROJECT_ID}/errors`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(page.getByText('No unresolved issues')).toBeVisible({
      timeout: 30_000,
    })
  })

  test('shows the latest event of an issue in full', async ({ page }) => {
    await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/errors/${ISSUES[0].$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Latest event')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByText('src/checkout.ts').first()).toBeVisible()
    await expect(page.getByText('/cart -> /checkout')).toBeVisible()
    await expect(page.getByText('Recent events')).toBeVisible()
    await attachScreenshot(page, 'issue')
  })

  test('resolves an issue in a release', async ({ page }) => {
    const calls = await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/errors/${ISSUES[0].$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await page.getByRole('button', { name: 'Resolve', exact: true }).click({
      timeout: 30_000,
    })
    await page.getByRole('menuitem', { name: 'Resolve in release' }).click()
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('textbox').fill('1.5.0')
    await dialog.getByRole('button', { name: 'Resolve', exact: true }).click()

    await expect
      .poll(() => calls.updates.at(-1))
      .toMatchObject({
        status: 'resolved',
        resolvedInRelease: '1.5.0',
      })
    await expect(page.getByRole('button', { name: 'Unresolve' })).toBeVisible()
  })

  test('mutes an issue forever and unmutes it', async ({ page }) => {
    const calls = await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/errors/${ISSUES[0].$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await page.getByRole('button', { name: 'Ignore', exact: true }).click({
      timeout: 30_000,
    })
    await page.getByRole('menuitem', { name: 'Forever' }).click()
    await expect
      .poll(() => calls.updates.at(-1))
      .toMatchObject({
        status: 'muted',
      })
    await expect(page.getByText('Muted', { exact: true }).first()).toBeVisible()

    await page.getByRole('button', { name: 'Unmute' }).click()
    await expect
      .poll(() => calls.updates.at(-1))
      .toMatchObject({
        status: 'unresolved',
      })
  })

  test('spreads a tag over its values', async ({ page }) => {
    await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/errors/${ISSUES[0].$id}/tags`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Chrome')).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('75%')).toBeVisible()
    await attachScreenshot(page, 'tags')
  })

  test('keeps actions and settings from members who cannot change issues', async ({
    page,
  }) => {
    await setup(page, { scopes: READER_SCOPES })
    await page.goto(`/projects/${PROJECT_ID}/errors/${ISSUES[0].$id}`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Latest event')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('button', { name: 'Resolve', exact: true }),
    ).toHaveCount(0)
    await expect(page.getByRole('tab', { name: 'Settings' })).toHaveCount(0)
  })

  test('creates a release', async ({ page }) => {
    const calls = await setup(page)
    await page.goto(`/projects/${PROJECT_ID}/errors/releases`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('No releases yet')).toBeVisible({
      timeout: 30_000,
    })
    await page.getByRole('button', { name: 'Create release' }).first().click()
    await page.locator('#release-version').fill('1.5.0')
    await page.locator('#release-environment').fill('production')
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect
      .poll(() => calls.releases.at(-1))
      .toMatchObject({
        version: '1.5.0',
        environment: 'production',
        status: 'active',
      })
    await expect(page.getByRole('cell', { name: '1.5.0' })).toBeVisible()
    await attachScreenshot(page, 'releases')
  })

  test('keeps release changes from members who cannot change issues', async ({
    page,
  }) => {
    await setup(page, {
      scopes: READER_SCOPES,
      releases: [
        {
          $id: 'release0000000000000001',
          $createdAt: ago(DAY),
          $updatedAt: ago(DAY),
          version: '1.4.0',
          environment: 'production',
          deploymentId: '',
          commit: 'a1b2c3d4e5f6a7b8',
          url: '',
          dateReleased: ago(DAY),
          ordinal: 1,
          status: 'active',
          notes: '',
        },
      ],
    })
    await page.goto(`/projects/${PROJECT_ID}/errors/releases`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByRole('cell', { name: '1.4.0' })).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('button', { name: 'Create release' }).first(),
    ).toBeDisabled()
    await expect(page.getByRole('button', { name: /actions/i })).toHaveCount(0)
  })
})

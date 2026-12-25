import type { Page, Route, WebSocketRoute } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { RUNTIME_CONFIG_WINDOW_KEY } from '../src/lib/runtime-config-shared'
import { expect, test } from './fixtures'

/**
 * The project activation bar: every page of a Cloud project that has never
 * received a non-Console request carries an inline bar with two ways in:
 * Connect with an SDK (the Connect dialog's SDK tab) and Connect with MCP (its
 * MCP tab, or the onboarding's first prompt once an agent is connected). The
 * bar turns green when an SDK's first ping arrives over realtime, or when a
 * poll sees `firstAccessedAt`.
 *
 * The Appwrite API and the realtime socket are mocked at the network layer and
 * the real console pages are asserted.
 */

const NOW = new Date().toISOString()
const CREATED = new Date(Date.now() - 2 * 3_600_000).toISOString()

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'platforms.read',
  'platforms.write',
  'keys.read',
  'keys.write',
  'users.read',
  'users.write',
  'teams.read',
  'teams.write',
  'billing.read',
] satisfies Models.Roles['scopes']

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: CREATED,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: CREATED,
  status: true,
  labels: [],
  passwordUpdate: CREATED,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  // The Rewind strip hides the bar until it is dismissed.
  prefs: { 'console.dismissedBanners': 'rewind-2026-12' },
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: CREATED,
  $updatedAt: NOW,
  name: 'Acme',
  billingPlan: 'tier-0',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: CREATED,
  $updatedAt: NOW,
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
  services: [] as Models.Project['services'],
  authMethods: [] as Models.Project['authMethods'],
} satisfies Partial<Models.Project>

type ProjectState = {
  firstAccessedAt: string
  pingCount?: number
  mcpAccessedAt?: string
  /** The account has a coding agent signed in to Appwrite MCP. */
  mcpConnected?: boolean
  /** Onboarding rewards the organization holds; claims add to it. */
  rewards?: string[]
}

/** A third-party MCP client's consent, as a coding agent leaves after sign-in. */
const AGENT_CONSENT = {
  $id: 'consent0000000000000001',
  $createdAt: CREATED,
  $updatedAt: NOW,
  userId: ACCOUNT.$id,
  appId: '',
  cimdUrl: 'https://agent.example.com/oauth/client-metadata.json',
  scopes: ['account'],
} satisfies Partial<Models.Oauth2Consent>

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
async function mockAppwriteApi(page: Page, state: ProjectState) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.startsWith('/v1/')
      ? url.pathname.slice('/v1'.length)
      : undefined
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
    const project = {
      ...PROJECT,
      firstAccessedAt: state.firstAccessedAt,
      pingCount: state.pingCount ?? 0,
      mcpAccessedAt: state.mcpAccessedAt ?? '',
    }

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/rewards' && request.method() === 'POST') {
      const { rewardId } = request.postDataJSON()
      state.rewards = [...(state.rewards ?? []), rewardId]
      return json(201, {
        $id: `credit-${rewardId}`,
        couponId: `onboarding-${rewardId}`,
        credits: 5,
      })
    }
    if (apiPath === `/organizations/${ORGANIZATION.$id}/credits`) {
      const credits = (state.rewards ?? []).map((id) => ({
        $id: `credit-${id}`,
        couponId: `onboarding-${id}`,
      }))
      return json(200, { total: credits.length, credits })
    }
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/consents') {
      const consents = state.mcpConnected ? [AGENT_CONSENT] : []
      return json(200, { total: consents.length, consents })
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
      return json(200, { total: 1, projects: [project] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT_ID}` ||
      apiPath === `/projects/${PROJECT_ID}/console-access`
    )
      return json(200, project)
    if (apiPath.endsWith('/platforms'))
      return json(200, { total: 0, platforms: [] })
    if (apiPath.endsWith('/keys')) return json(200, { total: 0, keys: [] })
    if (apiPath === '/usage/events' || apiPath === '/usage/gauges')
      return json(200, { interval: '1h', metrics: [] })

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

/**
 * Console realtime: answers the handshake, records every subscription, and
 * hands back `emit()` to deliver an event to all of them, the way Appwrite
 * fans `projects.<id>.ping` out to the `console` channel.
 */
async function mockRealtime(page: Page) {
  const sockets: { ws: WebSocketRoute; subscriptions: Set<string> }[] = []

  await page.routeWebSocket(
    (url) => url.pathname.endsWith('/realtime'),
    (ws) => {
      const socket = { ws, subscriptions: new Set<string>() }
      sockets.push(socket)
      ws.onMessage((message) => {
        const frame = JSON.parse(String(message)) as {
          type?: string
          data?: { subscriptionId?: string }[]
        }
        if (frame.type !== 'subscribe') return
        for (const row of frame.data ?? []) {
          if (row.subscriptionId) socket.subscriptions.add(row.subscriptionId)
        }
      })
      ws.send(
        JSON.stringify({
          type: 'connected',
          data: { channels: ['console'], user: ACCOUNT },
        }),
      )
    },
  )

  return {
    subscribed: () => sockets.some((s) => s.subscriptions.size > 0),
    emit(event: string, payload: Record<string, unknown>) {
      for (const { ws, subscriptions } of sockets) {
        if (subscriptions.size === 0) continue
        ws.send(
          JSON.stringify({
            type: 'event',
            data: {
              events: [event],
              channels: ['console'],
              timestamp: new Date().toISOString(),
              payload,
              subscriptions: [...subscriptions],
            },
          }),
        )
      }
    },
  }
}

type Captured = [string, Record<string, unknown> | undefined]

/** Turns analytics on with a Plausible stub that records every call. */
async function captureAnalytics(page: Page) {
  await page.route('https://plausible.test/**', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: '' }),
  )
  await page.addInitScript((key) => {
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
    const events: unknown[] = []
    Object.assign(window, {
      __analytics: events,
      plausible: (
        name: string,
        options?: { props?: Record<string, unknown> },
      ) => {
        events.push([name, options?.props])
      },
    })
  }, RUNTIME_CONFIG_WINDOW_KEY)

  const events = () =>
    page.evaluate(
      () => (window as unknown as { __analytics: Captured[] }).__analytics,
    )
  return {
    /** Waits for the event and returns the props of its first call. */
    async props(name: string) {
      await expect
        .poll(async () => (await events()).map(([event]) => event), {
          timeout: 15_000,
        })
        .toContain(name)
      return (await events()).find(([event]) => event === name)?.[1]
    },
    async count(name: string) {
      return (await events()).filter(([event]) => event === name).length
    },
  }
}

async function readClipboard(page: Page) {
  return page.evaluate(() => navigator.clipboard.readText())
}

/**
 * Pins the console profile, so the spec never relies on the endpoint's, and
 * the onboarding credits test's variant, so the account's split never decides.
 */
async function useCloudProfile(
  page: Page,
  credits: 'community' | 'activation' = 'community',
) {
  await page.addInitScript((credits) => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: {} }),
    )
    window.localStorage.setItem('theme', 'light')
    window.localStorage.setItem(
      'debug:abTests',
      JSON.stringify({ 'onboarding-credits-2026-12': credits }),
    )
  }, credits)
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({
      animations: 'disabled',
      path: test.info().outputPath(`${name}.png`),
    }),
    contentType: 'image/png',
  })
}

function activationBar(page: Page) {
  return page.getByRole('region', { name: 'Project activation' })
}

test.describe('project activation bar (mocked API)', () => {
  test.beforeEach(async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.setViewportSize({ width: 1440, height: 900 })
    await useCloudProfile(page)
  })

  test('connects with an SDK and turns green on the first ping', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { firstAccessedAt: '' })
    const realtime = await mockRealtime(page)
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })
    await expect(bar.getByText('Waiting for your first request.')).toBeVisible()
    await expect(bar.getByText('2 hours ago')).toBeVisible()
    await expect(
      bar.getByRole('button', { name: 'Connect with MCP' }),
    ).toBeVisible()
    await page.waitForTimeout(1_500)
    await attachScreenshot(page, 'activation-bar-waiting')

    // The SDK button opens the Connect dialog on its SDK tab.
    await bar.getByRole('button', { name: 'Connect with an SDK' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toBeVisible({ timeout: 15_000 })
    await expect(dialog.getByRole('tab', { name: 'SDK' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)

    // The SDK's first `client.ping()` arrives over realtime. Polls still see
    // no request, so only the event can turn the bar green.
    await expect.poll(realtime.subscribed).toBe(true)
    realtime.emit(`projects.${PROJECT_ID}.ping`, { $id: PROJECT_ID })
    const live = page.getByRole('status').filter({
      hasText: 'First request received.',
    })
    await expect(live).toBeVisible({ timeout: 3_000 })
    await expect(
      live.getByText('Your app reached Appwrite through the SDK.'),
    ).toBeVisible()
    await expect(bar).toHaveCount(0)
    await page.waitForTimeout(500)
    await attachScreenshot(page, 'activation-bar-live')

    await live.getByRole('button', { name: 'Dismiss' }).click()
    await expect(live).toHaveCount(0)
  })

  test('connects with MCP and turns green when the agent reaches the project', async ({
    page,
  }) => {
    const state: ProjectState = { firstAccessedAt: '' }
    await mockAppwriteApi(page, state)
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })

    // No agent connected yet: the MCP button opens the dialog's MCP tab, and
    // starts checking for the first request every few seconds.
    await bar.getByRole('button', { name: 'Connect with MCP' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toBeVisible({ timeout: 15_000 })
    await expect(dialog.getByRole('tab', { name: 'MCP' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await page.keyboard.press('Escape')

    const stamp = new Date().toISOString()
    state.firstAccessedAt = stamp
    state.mcpAccessedAt = stamp
    const live = page.getByRole('status').filter({
      hasText: 'First request received.',
    })
    await expect(live).toBeVisible({ timeout: 15_000 })
    await expect(
      live.getByText('Your coding agent reached Appwrite through MCP.'),
    ).toBeVisible()
  })

  test('accounts offered activation credits earn them with the first request', async ({
    page,
  }) => {
    await useCloudProfile(page, 'activation')
    const state: ProjectState = { firstAccessedAt: '' }
    await mockAppwriteApi(page, state)
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    // The bar says the first request's credits are pending, in place of the
    // project's age.
    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })
    await expect(bar.getByText('$5 in credits pending.')).toBeVisible()
    await expect(bar.getByText('2 hours ago')).toHaveCount(0)
    await page.waitForTimeout(1_500)
    await attachScreenshot(page, 'activation-bar-credits')

    // The first request lands while the bar watches: the credits are claimed.
    await bar.getByRole('button', { name: 'Connect with an SDK' }).click()
    await page.keyboard.press('Escape')
    state.firstAccessedAt = new Date().toISOString()
    await expect(
      page.getByText('$5 in credits added to your organization.'),
    ).toBeVisible({ timeout: 15_000 })
    expect(state.rewards).toEqual(['api'])
  })

  test('copies the first prompt once an agent is connected to MCP', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { firstAccessedAt: '', mcpConnected: true })
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })
    const copy = bar.getByRole('button', { name: 'Copy MCP prompt' })
    await expect(copy).toBeVisible({ timeout: 15_000 })
    await expect(
      bar.getByRole('button', { name: 'Connect with MCP' }),
    ).toHaveCount(0)
    await page.waitForTimeout(500)
    await attachScreenshot(page, 'activation-bar-mcp-connected')

    await copy.click()
    const prompt = await readClipboard(page)
    expect(
      prompt.startsWith('Build a team task board with TanStack Start'),
    ).toBe(true)
    expect(prompt).toContain('my Appwrite project "Acme"')
    expect(prompt).toContain('Deploy it on Appwrite Sites')
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  test('tracks the bar from first view to the first request', async ({
    page,
  }) => {
    const analytics = await captureAnalytics(page)
    const state: ProjectState = { firstAccessedAt: '' }
    await mockAppwriteApi(page, state)
    const realtime = await mockRealtime(page)
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })
    expect(await analytics.props('Project Activation Bar Shown')).toMatchObject(
      {
        age: 'under-1d',
        mcpConnected: false,
      },
    )

    await bar.getByRole('button', { name: 'Connect with an SDK' }).click()
    await analytics.props('Project Activation SDK Connect Clicked')
    await expect(page.getByRole('dialog')).toBeVisible({ timeout: 15_000 })
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)

    // The agent signs in while the MCP tab is open.
    await bar.getByRole('button', { name: 'Connect with MCP' }).click()
    await analytics.props('Project Activation MCP Connect Clicked')
    await expect(page.getByRole('dialog')).toBeVisible({ timeout: 15_000 })
    state.mcpConnected = true
    expect(
      await analytics.props('Project Activation MCP Connected'),
    ).toMatchObject({ cta: 'mcp' })
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)

    await bar.getByRole('button', { name: 'Copy MCP prompt' }).click()
    await analytics.props('Project Activation MCP Prompt Copied')

    await expect.poll(realtime.subscribed).toBe(true)
    realtime.emit(`projects.${PROJECT_ID}.ping`, { $id: PROJECT_ID })
    expect(await analytics.props('Project Activated')).toMatchObject({
      via: 'sdk',
      cta: 'prompt',
    })

    await page
      .getByRole('status')
      .filter({ hasText: 'First request received.' })
      .getByRole('button', { name: 'Dismiss' })
      .click()
    await analytics.props('Project Activation Dismissed')
    // Each happens once, however often the bar re-renders.
    expect(await analytics.count('Project Activation Bar Shown')).toBe(1)
    expect(await analytics.count('Project Activated')).toBe(1)
  })

  test('stays away once the project has received a request', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { firstAccessedAt: CREATED })
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(
      page.getByRole('heading', { name: 'API keys', exact: true }),
    ).toBeVisible({
      timeout: 30_000,
    })
    await expect(activationBar(page)).toHaveCount(0)
    await expect(page.getByText('First request received.')).toHaveCount(0)
  })

  test('can be hidden for 24 hours', async ({ page }) => {
    const analytics = await captureAnalytics(page)
    await mockAppwriteApi(page, { firstAccessedAt: '' })
    await page.goto(`/projects/${PROJECT_ID}/overview`, {
      waitUntil: 'domcontentloaded',
    })

    const bar = activationBar(page)
    await expect(bar).toBeVisible({ timeout: 30_000 })
    await bar.getByRole('button', { name: 'Hide for 24 hours' }).click()
    await expect(bar).toHaveCount(0)
    await analytics.props('Project Activation Snoozed')

    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(
      page.getByRole('heading', { name: 'API keys', exact: true }),
    ).toBeVisible({
      timeout: 30_000,
    })
    await expect(activationBar(page)).toHaveCount(0)
  })
})

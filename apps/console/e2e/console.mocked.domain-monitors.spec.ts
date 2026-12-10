import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Uptime monitors on a site's and a function's Domains tab. A Monitor column
 * shows the state of the HTTP monitor that requests each domain and links to
 * it; a verified domain with none offers Monitor uptime, which opens Create
 * monitor on an HTTP check of the domain. The row's menu and context menu
 * offer the same, and so does the context menu of the site or function in
 * its list, with a domain to pick. A domain whose DNS is not verified yet
 * waits, and an email domain gets nothing. With monitors off, the column is
 * gone.
 *
 * The Appwrite API is mocked at the network layer.
 */

const NOW = '2026-12-10T09:30:00.000+00:00'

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

const DOMAINS = {
  monitored: 'shop.example.com',
  unmonitored: 'www.example.com',
  pending: 'new.example.com',
  api: 'api.example.com',
  email: 'mail.example.com',
}

function rule(
  domain: string,
  status: string,
  resource: { type: 'site' | 'function'; id: string },
  protocol: 'http' | 'smtp' = 'http',
) {
  return {
    $id: domain.replaceAll('.', '-'),
    $createdAt: NOW,
    $updatedAt: NOW,
    domain,
    type: 'deployment',
    protocol,
    trigger: 'manual',
    redirectUrl: '',
    redirectStatusCode: 301,
    deploymentId: '',
    deploymentResourceType: resource.type,
    deploymentResourceId: resource.id,
    deploymentVcsProviderBranch: '',
    status,
    logs: '',
    renewAt: '',
  }
}

const SITE_RULES = [
  rule(DOMAINS.monitored, 'verified', { type: 'site', id: SITE.$id }),
  rule(DOMAINS.unmonitored, 'verified', { type: 'site', id: SITE.$id }),
  rule(DOMAINS.pending, 'created', { type: 'site', id: SITE.$id }),
]

const FUNCTION_RULES = [
  rule(DOMAINS.api, 'verified', { type: 'function', id: FUNCTION.$id }),
  rule(
    DOMAINS.email,
    'verified',
    { type: 'function', id: FUNCTION.$id },
    'smtp',
  ),
]

/** An HTTP monitor as the API returns it. */
function httpMonitor(id: string, name: string, url: string, status: string) {
  return {
    $id: id,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    type: 'http',
    enabled: true,
    status,
    severity: 'warning',
    resourceType: '',
    resourceId: '',
    rules: [],
    url,
    method: 'GET',
    interval: 60,
    timeout: 10,
    cooldown: 3600,
    notify: ['owner'],
    evaluatedAt: NOW,
  }
}

/** The site's storefront is already checked, on a path of its domain. */
const SHOP_MONITOR = httpMonitor(
  'monitor000000000000001',
  'Storefront health',
  `https://${DOMAINS.monitored}/health`,
  'firing',
)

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
 * served live. A monitor created through the API joins `monitors`.
 */
async function mockAppwriteApi(
  page: Page,
  { created = [] }: { created?: unknown[] } = {},
) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
  const monitors: unknown[] = [SHOP_MONITOR]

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
    if (apiPath === '/monitors/http' && request.method() === 'POST') {
      const body = request.postDataJSON()
      created.push(body)
      const monitor = httpMonitor(
        body.monitorId ?? 'monitor000000000000010',
        body.name,
        body.url,
        'ok',
      )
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
    if (apiPath === '/alerts') return json(200, { total: 0, alerts: [] })
    if (apiPath === '/proxy/rules') {
      const forFunction = decodeURIComponent(url.search).includes(
        FUNCTION.$id,
      )
      const rules = forFunction ? FUNCTION_RULES : SITE_RULES
      return json(200, { total: rules.length, rules })
    }
    if (apiPath === '/sites') return json(200, { total: 1, sites: [SITE] })
    if (apiPath === '/functions')
      return json(200, { total: 1, functions: [FUNCTION] })
    if (apiPath === `/sites/${SITE.$id}`) return json(200, SITE)
    if (apiPath === `/functions/${FUNCTION.$id}`) return json(200, FUNCTION)
    if (apiPath.endsWith('/deployments'))
      return json(200, { total: 0, deployments: [] })
    if (apiPath === '/domains') return json(200, { total: 0, domains: [] })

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
      return json(200, {
        roles: ['owner'],
        scopes: [
          'projects.read',
          'projects.write',
          'monitors.read',
          'monitors.write',
          'rules.read',
          'rules.write',
          'sites.read',
          'sites.write',
          'functions.read',
          'functions.write',
        ],
      })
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

/** Pins the console profile, with or without monitors. */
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

const row = (page: Page, domain: string) =>
  page.getByRole('row').filter({ hasText: domain })

test.describe('domain monitors', () => {
  test('a site domain shows its monitor and creates an uptime check', async ({
    page,
  }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE.$id}/domains`, {
      waitUntil: 'domcontentloaded',
    })

    const monitored = row(page, DOMAINS.monitored)
    const unmonitored = row(page, DOMAINS.unmonitored)
    const pending = row(page, DOMAINS.pending)
    await expect(
      page.getByRole('columnheader', { name: 'Monitor', exact: true }),
    ).toBeVisible({ timeout: 30_000 })

    // A monitor on any URL of the domain is its monitor, and links to it.
    const status = monitored.getByRole('link', { name: 'Firing' })
    await expect(status).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/monitors/${SHOP_MONITOR.$id}`,
    )
    await expect(
      monitored.getByRole('button', { name: 'Monitor uptime' }),
    ).toHaveCount(0)

    // A domain whose DNS is not verified waits.
    await expect(
      pending.getByRole('button', { name: 'Monitor uptime' }),
    ).toBeDisabled()
    await pending.getByRole('button', { name: 'Actions' }).click()
    await expect(
      page.getByRole('menuitem', { name: /Monitor uptime/ }),
    ).toBeDisabled()
    await page.keyboard.press('Escape')

    // The monitored row's context menu opens its monitor.
    await monitored.click({ button: 'right', position: { x: 400, y: 10 } })
    await expect(
      page.getByRole('menuitem', { name: 'View monitor' }),
    ).toBeVisible()
    await page.keyboard.press('Escape')
    await attachScreenshot(page, 'site-domains')

    await unmonitored.getByRole('button', { name: 'Monitor uptime' }).click()
    await expect(
      page.locator(`input[value="https://${DOMAINS.unmonitored}"]`),
    ).toBeVisible()
    await attachScreenshot(page, 'site-create')
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as { monitorId?: string; name?: string; url?: string }
    expect(body.name).toBe(`Uptime · ${DOMAINS.unmonitored}`)
    expect(body.url).toBe(`https://${DOMAINS.unmonitored}`)
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/monitors/${body.monitorId}$`),
    )
  })

  test('a function domain creates an uptime check from its menu', async ({
    page,
  }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(
      `/projects/${PROJECT_ID}/functions/${FUNCTION.$id}/domains`,
      { waitUntil: 'domcontentloaded' },
    )

    const api = row(page, DOMAINS.api)
    const email = row(page, DOMAINS.email)
    await expect(api.getByRole('button', { name: 'Monitor uptime' })).toBeVisible(
      { timeout: 30_000 },
    )

    // An email domain answers no HTTP request: nothing to monitor.
    await expect(email).not.toContainText('Monitor uptime')
    await email.getByRole('button', { name: 'Actions' }).click()
    await expect(page.getByRole('menuitem', { name: 'Delete' })).toBeVisible()
    await expect(
      page.getByRole('menuitem', { name: /Monitor uptime/ }),
    ).toHaveCount(0)
    await page.keyboard.press('Escape')

    await api.click({ button: 'right', position: { x: 400, y: 10 } })
    await expect(
      page.getByRole('menuitem', { name: 'Monitor uptime' }),
    ).toBeVisible()
    await page.keyboard.press('Escape')

    await api.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Monitor uptime' }).click()
    await expect(
      page.locator(`input[value="https://${DOMAINS.api}"]`),
    ).toBeVisible()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as { name?: string; url?: string }
    expect(body.name).toBe(`Uptime · ${DOMAINS.api}`)
    expect(body.url).toBe(`https://${DOMAINS.api}`)
  })

  test('a site in the sites list monitors a domain from its context menu', async ({
    page,
  }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/sites`, {
      waitUntil: 'domcontentloaded',
    })

    const site = page.getByText(SITE.name, { exact: true }).first()
    await expect(site).toBeVisible({ timeout: 30_000 })
    await site.click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Monitor uptime' }).hover()

    // The watched domain shows its monitor's state; an unverified one waits.
    await expect(
      page.getByRole('menuitem', { name: `${DOMAINS.monitored} Firing` }),
    ).toBeVisible()
    await expect(
      page.getByRole('menuitem', { name: new RegExp(DOMAINS.pending) }),
    ).toBeDisabled()
    await attachScreenshot(page, 'sites-list-menu')

    await page
      .getByRole('menuitem', { name: DOMAINS.unmonitored, exact: true })
      .click()
    await expect(
      page.locator(`input[value="https://${DOMAINS.unmonitored}"]`),
    ).toBeVisible()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as { name?: string; url?: string }
    expect(body.name).toBe(`Uptime · ${DOMAINS.unmonitored}`)
    expect(body.url).toBe(`https://${DOMAINS.unmonitored}`)
  })

  test('a function in the functions list monitors a domain from its context menu', async ({
    page,
  }) => {
    const created: unknown[] = []
    await useProfile(page, true)
    await mockAppwriteApi(page, { created })
    await page.goto(`/projects/${PROJECT_ID}/functions`, {
      waitUntil: 'domcontentloaded',
    })

    const func = page.getByText(FUNCTION.name, { exact: true }).first()
    await expect(func).toBeVisible({ timeout: 30_000 })
    await func.click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Monitor uptime' }).hover()

    // The email domain answers no HTTP request, so it is not offered.
    const domain = page.getByRole('menuitem', { name: DOMAINS.api, exact: true })
    await expect(domain).toBeVisible()
    await expect(
      page.getByRole('menuitem', { name: DOMAINS.email }),
    ).toHaveCount(0)
    await domain.click()
    await expect(
      page.locator(`input[value="https://${DOMAINS.api}"]`),
    ).toBeVisible()
    await page.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    const body = created[0] as { name?: string; url?: string }
    expect(body.name).toBe(`Uptime · ${DOMAINS.api}`)
    expect(body.url).toBe(`https://${DOMAINS.api}`)
  })

  test('shows no Monitor column while monitors are off', async ({ page }) => {
    await useProfile(page, false)
    await mockAppwriteApi(page)
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE.$id}/domains`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(row(page, DOMAINS.unmonitored)).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('columnheader', { name: 'Monitor', exact: true }),
    ).toHaveCount(0)
    await expect(page.getByText('Monitor uptime')).toHaveCount(0)
  })
})

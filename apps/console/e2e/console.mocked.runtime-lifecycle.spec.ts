import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * The runtime lifecycle banner on a site and a function, from the lifecycle
 * stage `GET /v1/sites/runtimes` and `GET /v1/functions/runtimes` return.
 */

const NOW = '2026-11-02T09:30:00.000+00:00'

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
  billingPlan: 'tier-0',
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
} satisfies Partial<Models.Project>

const SITE_ID = 'site0000000000000000001'
const FUNCTION_ID = 'func0000000000000000001'

const DAY = 86_400_000
const iso = (time: number) =>
  new Date(time).toISOString().replace('Z', '+00:00')

function runtime(id: string, fields: Record<string, unknown> = {}) {
  const [key, version] = [id.split('-')[0], id.split('-').slice(1).join('-')]
  return {
    $id: id,
    key,
    name: 'Node.js',
    version,
    base: '',
    image: `openruntimes/node:v5-${version}`,
    logo: 'node.png',
    supports: ['amd64', 'arm64'],
    stage: 'supported',
    deprecatedAt: null,
    frozenAt: null,
    migratedAt: null,
    removedAt: null,
    replacement: null,
    ...fields,
  }
}

const SITE = {
  $id: SITE_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme storefront',
  enabled: true,
  live: true,
  logging: true,
  framework: 'nextjs',
  adapter: 'ssr',
  buildRuntime: 'node-16.0',
  deploymentId: '',
  installCommand: 'npm install',
  buildCommand: 'npm run build',
  outputDirectory: './.next',
  fallbackFile: '',
  installationId: '',
  providerRepositoryId: '',
  providerBranch: '',
  providerRootDirectory: '',
  providerSilentMode: false,
  vars: [],
  scopes: [],
  timeout: 30,
  buildSpecification: 's-1vcpu-512mb',
  runtimeSpecification: 's-1vcpu-512mb',
}

const FUNCTION = {
  $id: FUNCTION_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Send receipts',
  enabled: true,
  live: true,
  logging: true,
  runtime: 'node-22',
  deploymentId: '',
  execute: [],
  events: [],
  schedule: '',
  timeout: 15,
  entrypoint: 'index.js',
  commands: 'npm install',
  vars: [],
  scopes: [],
  installationId: '',
  providerRepositoryId: '',
  providerBranch: '',
  providerRootDirectory: '',
  providerSilentMode: false,
  specification: 's-1vcpu-512mb',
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

/** Answers every `/v1` call on any region host; the app itself is served live. */
async function mockAppwriteApi(
  page: Page,
  runtimes: { sites?: unknown[]; functions?: unknown[] },
  site = SITE,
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

    if (apiPath === '/sites/runtimes')
      return json(200, {
        total: runtimes.sites?.length ?? 0,
        runtimes: runtimes.sites ?? [],
      })
    if (apiPath === '/functions/runtimes')
      return json(200, {
        total: runtimes.functions?.length ?? 0,
        runtimes: runtimes.functions ?? [],
      })
    if (apiPath === `/sites/${SITE_ID}`) return json(200, site)
    if (apiPath === `/functions/${FUNCTION_ID}`) return json(200, FUNCTION)
    if (apiPath === '/sites/frameworks')
      return json(200, {
        total: 1,
        frameworks: [
          {
            key: 'nextjs',
            name: 'Next.js',
            buildRuntime: 'node-26',
            runtimes: ['node-22', 'node-24', 'node-26'],
            adapters: [],
          },
        ],
      })
    if (apiPath === '/account') return json(200, ACCOUNT)
    // GET returns the prefs, PATCH the updated user. Answering PATCH with the
    // prefs alone replaces the cached account and sends it to /verify-email.
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/account/consents')
      return json(200, { total: 0, consents: [] })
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
    if (apiPath === '/console/plans') return json(200, { total: 0, plans: [] })
    if (apiPath === `/projects/${PROJECT_ID}/stages`)
      return json(200, { total: 0, stages: [] })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, { roles: ['owner'], scopes: ['projects.read'] })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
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

test.describe('runtime lifecycle banner (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
  })

  test('warns on a site whose runtime is deprecated', async ({ page }) => {
    const now = Date.now()
    await mockAppwriteApi(page, {
      sites: [
        runtime('node-16.0', {
          stage: 'deprecated',
          deprecatedAt: iso(now - 10 * DAY),
          frozenAt: iso(now + 60 * DAY),
          migratedAt: iso(now + 120 * DAY),
          replacement: 'node-26',
        }),
        runtime('node-26'),
      ],
    })

    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}`, {
      waitUntil: 'domcontentloaded',
    })
    const banner = page
      .getByRole('alert')
      .filter({ hasText: 'Runtime deprecated' })
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText('node-16.0 has reached its end of life.')
    await expect(banner).toContainText('such as node-26')
    await expect(
      banner.getByRole('link', { name: 'Change runtime' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/sites/${SITE_ID}/settings/runtime`,
    )
    if (process.env.RUNTIME_BANNER_SCREENSHOT) {
      // Let the loading splash fade before capturing.
      await page.waitForTimeout(2_000)
      await page.screenshot({
        path: `${process.env.RUNTIME_BANNER_SCREENSHOT}/site-deprecated.png`,
        clip: { x: 220, y: 100, width: 1220, height: 260 },
      })
    }
  })

  test('says builds are paused once the runtime is frozen', async ({
    page,
  }) => {
    const now = Date.now()
    await mockAppwriteApi(page, {
      sites: [
        runtime('node-16.0', {
          stage: 'frozen',
          deprecatedAt: iso(now - 70 * DAY),
          frozenAt: iso(now - 10 * DAY),
          migratedAt: iso(now + 50 * DAY),
          replacement: 'node-26',
        }),
      ],
    })

    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}`, {
      waitUntil: 'domcontentloaded',
    })
    const banner = page.getByRole('alert').filter({ hasText: 'Builds paused' })
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText('Appwrite moves this site to node-26')
    if (process.env.RUNTIME_BANNER_SCREENSHOT) {
      // Let the loading splash fade before capturing.
      await page.waitForTimeout(2_000)
      await page.screenshot({
        path: `${process.env.RUNTIME_BANNER_SCREENSHOT}/site-frozen.png`,
        clip: { x: 220, y: 100, width: 1220, height: 260 },
      })
    }
  })

  test('gives a notice on a function before its runtime reaches end of life', async ({
    page,
  }) => {
    const now = Date.now()
    await mockAppwriteApi(page, {
      functions: [
        runtime('node-22', {
          deprecatedAt: iso(now + 30 * DAY),
          frozenAt: iso(now + 90 * DAY),
          replacement: 'node-26',
        }),
      ],
    })

    await page.goto(
      `/projects/${PROJECT_ID}/functions/${FUNCTION_ID}/settings`,
      {
        waitUntil: 'domcontentloaded',
      },
    )
    const banner = page
      .getByRole('alert')
      .filter({ hasText: 'Runtime reaching end of life' })
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText('node-22 reaches its end of life on')
    await expect(
      banner.getByRole('link', { name: 'Change runtime' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/functions/${FUNCTION_ID}/settings/runtime`,
    )
    if (process.env.RUNTIME_BANNER_SCREENSHOT) {
      // Let the loading splash fade before capturing.
      await page.waitForTimeout(2_000)
      await page.screenshot({
        path: `${process.env.RUNTIME_BANNER_SCREENSHOT}/function-notice.png`,
        clip: { x: 220, y: 100, width: 1220, height: 260 },
      })
    }
  })

  test('shows nothing for a supported runtime', async ({ page }) => {
    await mockAppwriteApi(page, { sites: [runtime('node-16.0')] })

    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(page.getByText('Acme storefront').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByText('Runtime deprecated')).toHaveCount(0)
    await expect(page.getByText('Builds paused')).toHaveCount(0)
  })
})

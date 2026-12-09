import type { Page, Request, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

const NOW = '2026-12-01T08:00:00.000+00:00'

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
  name: 'Personal projects',
  billingPlan: 'tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT = {
  $id: 'proj0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
} satisfies Partial<Models.Project>

const INSTALLATION = {
  $id: 'inst0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  provider: 'github',
  organization: 'acme',
  providerInstallationId: '1',
}

const REPOSITORY = {
  id: '2001',
  name: 'platform',
  organization: 'acme',
  provider: 'github',
  private: true,
  defaultBranch: 'main',
  providerInstallationId: '1',
  authorized: true,
  pushedAt: NOW,
  variables: [],
  runtime: 'node-22',
  framework: 'react',
}

const ORDERS = 'orders000000000000000001'
const SHOP = 'shop00000000000000000001'
const DOCUMENTS = 'documents000000000000001'

type MockDatabase = Partial<Models.DedicatedDatabase> & {
  $id: string
  name: string
  api: string
  engine: 'postgresql' | 'mysql'
}

function dedicatedDatabase(
  $id: string,
  name: string,
  engine: 'postgresql' | 'mysql',
  api = '',
): MockDatabase {
  return {
    $id,
    $createdAt: NOW,
    $updatedAt: NOW,
    projectId: PROJECT.$id,
    name,
    api,
    engine,
    version: engine === 'postgresql' ? '17' : '8.4',
    specification: 's-2vcpu-4gb',
    hostname: `${$id}.fra.db.appwrite.network`,
    status: 'ready',
    containerStatus: 'running',
    lifecycleState: 'active',
    cpu: 2,
    memory: 4096,
    storage: 20,
    replicas: 0,
  }
}

const POSTGRES_DATABASES = [
  dedicatedDatabase(ORDERS, 'orders-prod', 'postgresql'),
  dedicatedDatabase(DOCUMENTS, 'documents', 'postgresql', 'documentsdb'),
]
const MYSQL_DATABASES = [dedicatedDatabase(SHOP, 'shop', 'mysql')]

const SITE_ID = 'site0000000000000000001'
const FUNCTION_ID = 'fn00000000000000000001'

type Resource = 'site' | 'function'

type Options = {
  connected: boolean
  previewDatabaseId: string
}

function site(options: Options, previewDatabaseId: string) {
  return {
    $id: SITE_ID,
    $createdAt: NOW,
    $updatedAt: NOW,
    name: 'web',
    enabled: true,
    live: true,
    logging: true,
    framework: 'react',
    deploymentId: '',
    scopes: [],
    vars: [],
    installationId: options.connected ? INSTALLATION.$id : '',
    providerRepositoryId: options.connected ? REPOSITORY.id : '',
    providerBranch: 'main',
    providerRootDirectory: './apps/web',
    providerSilentMode: false,
    previewDatabaseId,
  }
}

function functionModel(options: Options, previewDatabaseId: string) {
  return {
    $id: FUNCTION_ID,
    $createdAt: NOW,
    $updatedAt: NOW,
    name: 'api',
    enabled: true,
    live: true,
    logging: true,
    runtime: 'node-22',
    deploymentId: '',
    execute: ['any'],
    scopes: [],
    vars: [],
    events: [],
    schedule: '',
    timeout: 15,
    entrypoint: 'src/main.js',
    commands: 'npm install',
    installationId: options.connected ? INSTALLATION.$id : '',
    providerRepositoryId: options.connected ? REPOSITORY.id : '',
    providerBranch: 'main',
    providerRootDirectory: './functions/api',
    providerSilentMode: false,
    buildSpecification: 's-1vcpu-512mb',
    runtimeSpecification: 's-1vcpu-512mb',
    previewDatabaseId,
  }
}

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  return {
    'access-control-allow-origin': request.headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      request.headers()['access-control-request-headers'] ?? '*',
  }
}

async function mockAppwriteApi(page: Page, options: Options) {
  let previewDatabaseId = options.previewDatabaseId
  const updates: Request[] = []
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.addInitScript(() => {
    localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: {} }),
    )
  })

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
    const method = request.method()
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (
      method === 'PATCH' &&
      (apiPath === `/sites/${SITE_ID}/preview-database` ||
        apiPath === `/functions/${FUNCTION_ID}/preview-database`)
    ) {
      updates.push(request)
      previewDatabaseId = request.postDataJSON().databaseId
      return json(
        200,
        apiPath.startsWith('/sites/')
          ? site(options, previewDatabaseId)
          : functionModel(options, previewDatabaseId),
      )
    }

    if (apiPath === '/postgresql')
      return json(200, {
        total: POSTGRES_DATABASES.length,
        databases: POSTGRES_DATABASES,
      })
    if (apiPath === '/mysql')
      return json(200, {
        total: MYSQL_DATABASES.length,
        databases: MYSQL_DATABASES,
      })
    if (apiPath === '/mongo')
      return json(404, { message: 'Not found', code: 404 })

    if (apiPath === `/sites/${SITE_ID}`)
      return json(200, site(options, previewDatabaseId))
    if (apiPath === `/functions/${FUNCTION_ID}`)
      return json(200, functionModel(options, previewDatabaseId))
    if (apiPath.endsWith('/deployments'))
      return json(200, { total: 0, deployments: [] })
    if (apiPath.endsWith('/variables'))
      return json(200, { total: 0, variables: [] })
    if (apiPath === '/sites/frameworks')
      return json(200, { total: 0, frameworks: [] })
    if (apiPath === '/functions/runtimes')
      return json(200, { total: 0, runtimes: [] })
    if (apiPath === '/functions/specifications')
      return json(200, { total: 0, specifications: [] })

    if (apiPath === '/vcs/installations')
      return json(200, { total: 1, installations: [INSTALLATION] })
    if (apiPath === `/vcs/installations/${INSTALLATION.$id}`)
      return json(200, INSTALLATION)
    const repositoryPath = `/vcs/github/installations/${INSTALLATION.$id}/providerRepositories/${REPOSITORY.id}`
    if (apiPath === repositoryPath) return json(200, REPOSITORY)
    if (apiPath === `${repositoryPath}/branches`)
      return json(200, { total: 1, branches: [{ name: 'main' }] })
    if (apiPath === `${repositoryPath}/contents`)
      return json(200, { total: 0, contents: [] })

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return method === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/console/variables')
      return json(200, {
        _APP_REVIEWS_ENABLED: false,
        _APP_DOMAIN_SITES: 'appwrite.network',
        _APP_DOMAIN_FUNCTIONS: 'fra.appwrite.run',
      })
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, {
        roles: ['owner'],
        scopes: [
          'projects.read',
          'projects.write',
          'functions.read',
          'functions.write',
          'sites.read',
          'sites.write',
          'databases.read',
          'databases.write',
          'vcs.read',
          'vcs.write',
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
      apiPath === `/projects/${PROJECT.$id}` ||
      apiPath === `/projects/${PROJECT.$id}/console-access`
    )
      return json(200, PROJECT)

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return { updates }
}

function gitSettingsPath(resource: Resource): string {
  return resource === 'site'
    ? `/projects/${PROJECT.$id}/sites/${SITE_ID}/settings/git`
    : `/projects/${PROJECT.$id}/functions/${FUNCTION_ID}/settings/git`
}

function previewDatabaseHeading(page: Page) {
  return page.getByRole('heading', { name: 'Preview database', exact: true })
}

function previewDatabaseCard(page: Page) {
  return page
    .locator('div.rounded-xl')
    .filter({ has: previewDatabaseHeading(page) })
    .last()
}

test.describe('preview database setting (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
  })

  for (const resource of ['site', 'function'] as const) {
    test(`a ${resource} turns its preview database on and off`, async ({
      page,
    }) => {
      const { updates } = await mockAppwriteApi(page, {
        connected: true,
        previewDatabaseId: '',
      })
      await page.goto(gitSettingsPath(resource), {
        waitUntil: 'domcontentloaded',
      })

      await expect(previewDatabaseHeading(page)).toBeVisible({
        timeout: 30_000,
      })
      await expect(
        page.getByText(
          'In preview deployments, DATABASE_URL and the APPWRITE_DATABASE_* variables are overridden to connect to the branch.',
        ),
      ).toBeVisible()
      await expect(
        page.getByText(
          'Production deployments are not changed and get no injected variables.',
        ),
      ).toBeVisible()
      await expect(
        page.getByText(
          'The first deployment from a new git branch may build before its database branch is ready, so build-time migrations should retry or run at start-up. Later pushes reuse the branch.',
        ),
      ).toBeVisible()
      await expect(
        page.getByText(
          'The branch is deleted when its pull request closes, or after 7 days without a push.',
        ),
      ).toBeVisible()
      await expect(
        page.getByText('Pull requests from forks do not get a preview branch.'),
      ).toBeVisible()
      await expect(
        page.getByText('Branch storage and running hours are billed.'),
      ).toBeVisible()

      const card = previewDatabaseCard(page)
      const select = card.getByRole('combobox', { name: 'Database' })
      const update = card.getByRole('button', { name: 'Update' })
      await expect(select).toContainText('Off')
      await expect(update).toBeDisabled()

      await select.click()
      await expect(page.getByRole('option')).toHaveText([
        'Off',
        'orders-prod (PostgreSQL)',
        'shop (MySQL)',
      ])
      await page
        .getByRole('option', { name: 'orders-prod (PostgreSQL)' })
        .click()
      await update.click()

      await expect.poll(() => updates.length).toBe(1)
      expect(updates[0].postDataJSON()).toEqual({ databaseId: ORDERS })
      await expect(page.getByText('Preview database updated')).toBeVisible()
      await expect(update).toBeDisabled()

      await select.click()
      await page.getByRole('option', { name: 'Off' }).click()
      await update.click()

      await expect.poll(() => updates.length).toBe(2)
      expect(updates[1].postDataJSON()).toEqual({ databaseId: '' })
      await expect(page.getByText('Preview database turned off')).toBeVisible()
    })

    test(`a ${resource} without a repository has no preview database setting`, async ({
      page,
    }) => {
      await mockAppwriteApi(page, { connected: false, previewDatabaseId: '' })
      await page.goto(gitSettingsPath(resource), {
        waitUntil: 'domcontentloaded',
      })

      await expect(
        page.getByRole('heading', { name: 'Repository', exact: true }),
      ).toBeVisible({ timeout: 30_000 })
      await expect(previewDatabaseHeading(page)).toHaveCount(0)
    })
  }

  test('a saved preview database shows as selected', async ({ page }) => {
    await mockAppwriteApi(page, { connected: true, previewDatabaseId: SHOP })
    await page.goto(gitSettingsPath('site'), {
      waitUntil: 'domcontentloaded',
    })

    await expect(previewDatabaseHeading(page)).toBeVisible({ timeout: 30_000 })
    const card = previewDatabaseCard(page)
    await expect(
      card.getByRole('combobox', { name: 'Database' }),
    ).toContainText('shop (MySQL)')
  })
})

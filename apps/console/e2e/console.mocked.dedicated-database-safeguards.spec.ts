import type { Locator, Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Safeguard banners for dedicated PostgreSQL and MySQL databases: what they
 * report, that adding a replica, PITR or a backup policy only happens after
 * a confirmation that states the price, that they follow every screen of the
 * database, and the nav warnings that point at each fix.
 *
 * The API is mocked at the network layer so the real pages run, and the
 * assertions are made on what the page shows and the requests it sends.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'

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
} satisfies Partial<Models.Organization<Models.Preferences>>

const PLAN = {
  $id: 'tier-1',
  name: 'Pro',
  order: 1,
  price: 25,
  selfService: true,
  supportsDedicatedDatabases: true,
  backupPolicies: 1,
}

const SERVICES = ['account', 'databases', 'tablesdb', 'project', 'storage']

const PROJECT = {
  $id: 'proj0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Shop',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
  services: SERVICES.map(($id) => ({
    $id,
    enabled: true,
  })) as Models.Project['services'],
} satisfies Partial<Models.Project>

const SPECIFICATION = {
  slug: 's-2vcpu-4gb',
  name: '2 vCPU, 4 GB',
  price: 25,
  storageOverageRate: 0,
  bandwidthOverageRate: 0,
  replicaRate: 1,
  pitrRate: 0.2,
  cpu: 2,
  memory: 4096,
  maxConnections: 100,
  includedStorage: 20,
  includedBandwidth: 100,
  enabled: true,
}

type MockDatabase = Partial<Models.DedicatedDatabase> & {
  $id: string
  name: string
  engine: 'postgresql' | 'mysql'
  replicas: number
  pitr: boolean
}

function dedicatedDatabase(
  $id: string,
  name: string,
  engine: 'postgresql' | 'mysql',
  replicas: number,
  pitr: boolean,
): MockDatabase {
  return {
    $id,
    $createdAt: NOW,
    $updatedAt: NOW,
    projectId: PROJECT.$id,
    name,
    api: '',
    engine,
    version: engine === 'postgresql' ? '17' : '8.4',
    specification: SPECIFICATION.slug,
    hostname: `${$id}.fra.db.appwrite.network`,
    status: 'ready',
    containerStatus: 'running',
    lifecycleState: 'active',
    cpu: 2,
    memory: 4096,
    storage: 20,
    replicas,
    syncMode: 'async',
    networkIPAllowlist: [],
    backupEnabled: true,
    pitr,
    pitrRetentionDays: pitr ? 7 : 0,
    sqlApiEnabled: true,
    sqlApiAllowedStatements: ['SELECT'],
    error: '',
  }
}

const ORDERS = 'ordersprod00000000000001'
const ANALYTICS = 'analytics000000000000001'
const LEGACY = 'legacyshop0000000000001'

type MockState = {
  specification: typeof SPECIFICATION & { currency?: string }
  postgres: MockDatabase[]
  mysql: MockDatabase[]
  policies: Record<string, unknown[]>
  prefs: Record<string, unknown>
  /** Database updates that change a safeguard (the SQL editor sends others). */
  updates: { databaseId: string; body: Record<string, unknown> }[]
  createdPolicies: Record<string, unknown>[]
}

function createState(plan = PLAN): MockState & { plan: typeof PLAN } {
  return {
    plan,
    specification: SPECIFICATION,
    postgres: [
      // No replicas, no PITR, no backup policy.
      dedicatedDatabase(ORDERS, 'orders-prod', 'postgresql', 0, false),
      // Replicas and PITR, but no backup policy.
      dedicatedDatabase(ANALYTICS, 'analytics', 'postgresql', 2, true),
    ],
    // No replicas; PITR on and a policy.
    mysql: [dedicatedDatabase(LEGACY, 'legacy-shop', 'mysql', 0, true)],
    policies: {
      [LEGACY]: [
        {
          $id: 'nightly',
          $createdAt: NOW,
          $updatedAt: NOW,
          name: 'Nightly',
          schedule: '0 3 * * *',
          retention: 7,
          enabled: true,
        },
      ],
    },
    prefs: {},
    updates: [],
    createdPolicies: [],
  }
}

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

async function mockAppwriteApi(
  page: Page,
  state: ReturnType<typeof createState>,
) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const method = request.method()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    if (!apiPath || method === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (apiPath === '/account') return json(200, { ...ACCOUNT, prefs: state.prefs })
    // GET returns the prefs, PATCH the updated user.
    if (apiPath === '/account/prefs') {
      if (method === 'PATCH') {
        state.prefs = request.postDataJSON().prefs
        return json(200, { ...ACCOUNT, prefs: state.prefs })
      }
      return json(200, state.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, {
        roles: ['owner'],
        scopes: ['projects.read', 'projects.write', 'databases.read', 'databases.write'],
      })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`)
      return json(200, state.plan)
    const offeredPlan = [state.plan].find(
      (item) => apiPath === `/console/plans/${item.$id}`,
    )
    if (offeredPlan) return json(200, offeredPlan)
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
    if (apiPath.endsWith('/stages')) return json(200, { total: 0, stages: [] })

    if (apiPath === '/console/databases') {
      const databases = [...state.postgres, ...state.mysql].map((db) => ({
        $id: db.$id,
        name: db.name,
        $createdAt: NOW,
        $updatedAt: NOW,
        enabled: true,
        type: db.engine,
        status: db.status,
        engine: db.engine,
        specification: db.specification,
        replicas: db.replicas,
        error: '',
        containerStatus: db.containerStatus,
        lifecycleState: db.lifecycleState,
        policies: [],
        archives: [],
      }))
      return json(200, { total: databases.length, databases })
    }
    if (
      apiPath === '/tablesdb' ||
      apiPath === '/documentsdb' ||
      apiPath === '/vectorsdb' ||
      apiPath === '/databases'
    )
      return json(200, { total: 0, databases: [] })
    if (apiPath.endsWith('/specifications'))
      return json(200, { total: 1, specifications: [state.specification] })

    for (const engine of ['postgresql', 'mysql'] as const) {
      const list = engine === 'postgresql' ? state.postgres : state.mysql
      if (apiPath === `/${engine}`)
        return json(200, { total: list.length, databases: list })
      const prefix = `/${engine}/`
      if (!apiPath.startsWith(prefix)) continue
      const [databaseId, ...rest] = apiPath.slice(prefix.length).split('/')
      const database = list.find((db) => db.$id === databaseId)
      if (!database)
        return json(404, { message: 'Database not found', code: 404 })
      const sub = rest.join('/')
      if (sub === '') {
        if (method === 'PATCH') {
          const body = request.postDataJSON() as Record<string, unknown>
          if ('replicas' in body || 'pitr' in body) {
            state.updates.push({ databaseId, body })
          }
          Object.assign(database, body)
        }
        return json(200, database)
      }
      if (sub === 'backups/policies') {
        if (method === 'POST') {
          const body = request.postDataJSON() as Record<string, unknown>
          state.createdPolicies.push(body)
          const policy = { $id: body.policyId, $createdAt: NOW, $updatedAt: NOW, ...body }
          state.policies[databaseId] = [...(state.policies[databaseId] ?? []), policy]
          return json(201, policy)
        }
        const policies = state.policies[databaseId] ?? []
        return json(200, { total: policies.length, policies })
      }
      if (sub === 'backups') return json(200, { total: 0, backups: [] })
      if (sub === 'replicas') return json(200, { total: 0, replicas: [] })
      if (sub === 'operations') return json(200, { total: 0, operations: [] })
      if (sub === 'executions')
        return json(200, { columns: [], rows: [], rowCount: 0, duration: 0 })
      return json(200, { total: 0 })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

function databasePath(engine: 'postgres' | 'mysql', databaseId: string) {
  return `/projects/${PROJECT.$id}/databases/${engine}/${databaseId}/sql`
}

function safeguardsBanner(page: Page) {
  return page.getByRole('region', { name: 'Database safeguards' })
}

/** The database tools in the sidebar (Monitor, Backups, Settings, …). */
function databaseNav(page: Page) {
  return page.locator('#database-admin-nav')
}

/** The sections of a database's settings page (General, Replication, …). */
function settingsNav(page: Page) {
  return page.getByTestId('settings-navigation')
}

function navWarning(nav: Locator, item: string) {
  return nav
    .getByRole('link', { name: item })
    .getByTestId('database-safeguard-warning')
}

test.describe('dedicated database safeguards (mocked API)', () => {
  test('names the databases without replicas or PITR on the list', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(`/projects/${PROJECT.$id}/databases`, {
      waitUntil: 'domcontentloaded',
    })

    const banner = page
      .getByRole('alert')
      .filter({ hasText: 'Some dedicated databases are not fully protected' })
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner.getByRole('link', { name: 'orders-prod' })).toBeVisible()
    await expect(banner.getByRole('link', { name: 'legacy-shop' })).toBeVisible()
    await expect(banner.getByRole('link', { name: 'analytics' })).toHaveCount(0)
  })

  test('lists what a database is missing and offers each fix', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(databasePath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const banner = safeguardsBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText('No read replicas')
    await expect(banner).toContainText('Point-in-time recovery is off.')
    await expect(banner).toContainText('No scheduled backups.')
    for (const action of ['Add replicas', 'Enable PITR', 'Add daily backup']) {
      await expect(banner.getByRole('button', { name: action })).toBeVisible()
    }
  })

  test('adds replicas only after confirming the price', async ({ page }) => {
    const state = createState()
    await mockAppwriteApi(page, state)
    await page.goto(databasePath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    await safeguardsBanner(page)
      .getByRole('button', { name: 'Add replicas' })
      .click({ timeout: 30_000 })

    const dialog = page.getByRole('dialog', { name: 'Add read replicas' })
    await expect(dialog.getByText('$25/mo', { exact: true })).toBeVisible()
    await expect(dialog.getByText('+$25/mo')).toBeVisible()
    await dialog.getByRole('button', { name: 'Increase replica count' }).click()
    await expect(dialog.getByText('+$50/mo')).toBeVisible()
    expect(state.updates).toEqual([])

    await dialog.getByRole('button', { name: 'Add replicas' }).click()

    await expect.poll(() => state.updates).toHaveLength(1)
    expect(state.updates[0]).toMatchObject({
      databaseId: ORDERS,
      body: { replicas: 2 },
    })
    await expect(dialog).toBeHidden()
    await expect(safeguardsBanner(page)).not.toContainText('No read replicas')
  })

  test('quotes a database in the currency Cloud prices it in', async ({
    page,
  }) => {
    const state = createState({
      ...PLAN,
      price: 20,
      currency: 'GBP',
      databaseComputeCredit: 8,
    } as typeof PLAN)
    state.specification = { ...SPECIFICATION, price: 38, currency: 'GBP' }
    await mockAppwriteApi(page, state)

    await page.goto(`/projects/${PROJECT.$id}/databases/create`, {
      waitUntil: 'domcontentloaded',
    })
    await page
      .getByText('PostgreSQL', { exact: true })
      .click({ timeout: 30_000 })
    await expect(page.getByText('£8/mo included').first()).toBeVisible()
    await expect(page.getByText('£38/mo', { exact: true }).first()).toBeVisible()
    // Two replicas at the full price, and PITR at a fifth of it.
    await expect(page.getByText('+£76/mo', { exact: true })).toBeVisible()
    await expect(page.getByText('+£7.60/mo', { exact: true })).toBeVisible()
    await expect(page.getByText('£121.60/mo', { exact: true })).toBeVisible()
    await expect(page.getByText('$')).toHaveCount(0)

    await page.goto(databasePath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })
    await safeguardsBanner(page)
      .getByRole('button', { name: 'Add replicas' })
      .click({ timeout: 30_000 })
    const dialog = page.getByRole('dialog', { name: 'Add read replicas' })
    await expect(dialog.getByText('£38/mo', { exact: true })).toBeVisible()
    await expect(dialog.getByText('+£38/mo')).toBeVisible()

    await page.goto(
      `/projects/${PROJECT.$id}/databases/postgres/${ORDERS}/settings/pitr`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(page.getByText('£7.60 per month')).toBeVisible({
      timeout: 30_000,
    })
  })

  test('turns on PITR with the chosen retention', async ({ page }) => {
    const state = createState()
    await mockAppwriteApi(page, state)
    await page.goto(databasePath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    await safeguardsBanner(page)
      .getByRole('button', { name: 'Enable PITR' })
      .click({ timeout: 30_000 })

    const dialog = page.getByRole('dialog', {
      name: 'Enable point-in-time recovery',
    })
    await expect(dialog.getByText('+$5/mo')).toBeVisible()
    await dialog.getByLabel('PITR retention (days)').fill('36')
    await expect(dialog.getByRole('button', { name: 'Enable PITR' })).toBeDisabled()
    await dialog.getByLabel('PITR retention (days)').fill('14')
    await dialog.getByRole('button', { name: 'Enable PITR' }).click()

    await expect.poll(() => state.updates).toHaveLength(1)
    expect(state.updates[0]).toMatchObject({
      databaseId: ORDERS,
      body: { pitr: true, pitrRetentionDays: 14 },
    })
  })

  test('adds the daily backup preset', async ({ page }) => {
    const state = createState()
    await mockAppwriteApi(page, state)
    await page.goto(databasePath('postgres', ANALYTICS), {
      waitUntil: 'domcontentloaded',
    })

    const banner = safeguardsBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner.getByRole('button', { name: 'Add replicas' })).toHaveCount(0)
    await banner.getByRole('button', { name: 'Add daily backup' }).click()
    await page
      .getByRole('dialog', { name: 'Add a daily backup policy' })
      .getByRole('button', { name: 'Add daily backup' })
      .click()

    await expect.poll(() => state.createdPolicies).toHaveLength(1)
    expect(state.createdPolicies[0]).toMatchObject({
      name: 'Daily backup',
      schedule: '0 2 * * *',
      retention: 7,
      enabled: true,
    })
    await expect(banner).toBeHidden()
  })

  test('shows on settings and backups pages and stays dismissed', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(
      `/projects/${PROJECT.$id}/databases/mysql/${LEGACY}/settings/pitr`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(page.getByText('Point-in-time recovery (PITR)').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(safeguardsBanner(page)).toBeVisible()
    await expect(safeguardsBanner(page)).toContainText('No read replicas')

    await page.goto(
      `/projects/${PROJECT.$id}/databases/mysql/${LEGACY}/backups`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(safeguardsBanner(page)).toBeVisible({ timeout: 30_000 })

    await page.goto(databasePath('mysql', LEGACY), {
      waitUntil: 'domcontentloaded',
    })
    const banner = safeguardsBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await banner.getByRole('button', { name: 'Dismiss banner' }).click()
    await expect(banner).toBeHidden()

    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(page.getByText('SQL editor').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(safeguardsBanner(page)).toHaveCount(0)
    // Dismissing the banner does not fix the gap, so its nav warning stays.
    await expect(navWarning(databaseNav(page), 'Settings')).toBeVisible()
  })

  test('marks the nav items that turn on each missing safeguard', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(
      `/projects/${PROJECT.$id}/databases/postgres/${ORDERS}/settings`,
      { waitUntil: 'domcontentloaded' },
    )

    const sidebar = databaseNav(page)
    await expect(navWarning(sidebar, 'Settings')).toBeVisible({ timeout: 30_000 })
    await expect(navWarning(sidebar, 'Backups')).toBeVisible()
    await expect(navWarning(sidebar, 'Roles')).toHaveCount(0)

    const sections = settingsNav(page)
    await expect(navWarning(sections, 'Replication')).toBeVisible()
    await expect(navWarning(sections, 'PITR')).toBeVisible()
    await expect(navWarning(sections, 'Compute')).toHaveCount(0)

    // Fixing a gap from the banner clears only that gap's warning.
    await safeguardsBanner(page).getByRole('button', { name: 'Enable PITR' }).click()
    await page
      .getByRole('dialog', { name: 'Enable point-in-time recovery' })
      .getByRole('button', { name: 'Enable PITR' })
      .click()
    await expect.poll(() => state.updates).toHaveLength(1)
    await expect(navWarning(sections, 'PITR')).toHaveCount(0)
    await expect(navWarning(sections, 'Replication')).toBeVisible()
    await expect(navWarning(sidebar, 'Settings')).toBeVisible()

    // A database with replicas and PITR warns only on Backups.
    await page.goto(
      `/projects/${PROJECT.$id}/databases/postgres/${ANALYTICS}/settings`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(navWarning(sidebar, 'Backups')).toBeVisible({ timeout: 30_000 })
    await expect(navWarning(sidebar, 'Settings')).toHaveCount(0)
    await expect(navWarning(sections, 'Replication')).toHaveCount(0)
  })

  test('stays hidden when the plan has no dedicated databases', async ({
    page,
  }) => {
    const state = createState({ ...PLAN, supportsDedicatedDatabases: false })
    await mockAppwriteApi(page, state)

    await page.goto(databasePath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })
    await expect(page.getByText('SQL editor').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(safeguardsBanner(page)).toHaveCount(0)
    await expect(navWarning(databaseNav(page), 'Settings')).toHaveCount(0)
  })
})

import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import type { NativeDedicatedEngine } from '../src/lib/databases/native-dedicated-engine'
import { expect, test } from './fixtures'

/**
 * The branches tab of dedicated PostgreSQL and MySQL databases: what each
 * branch shows (status, expiry, estimated cost), the hour allowance per
 * project or across the organization, creating a branch with or without an
 * expiry, waiting for a new branch to be listed and to finish creating,
 * deleting one
 * only after a confirmation, a list that fails to load, and what still works
 * while the database is paused or suspended.
 *
 * The API is mocked at the network layer so the real pages run, and the
 * assertions are made on what the page shows and the requests it sends.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'

const WEEK_SECONDS = 7 * 24 * 3_600

const EXPIRES_AT = Math.floor(Date.now() / 1_000) + WEEK_SECONDS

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
  databaseBranchHours: 500,
  usage: {
    databaseBranchHours: {
      name: 'Database branch hours',
      unit: 'hour',
      currency: 'USD',
      price: 0.01,
      value: 1,
      invoiceDesc:
        'Hours database branches ran, beyond the hours your plan includes.',
    },
  },
}

function plan(usagePerProject: boolean) {
  return {
    ...PLAN,
    usagePerProject,
  }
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
  storageOverageRate: 0.25,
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

type MockBranch = {
  branchId: string
  branchName: string
  status: 'creating' | 'running' | 'sleeping'
  expiresAt: number | null
}

const ORDERS = 'ordersprod00000000000001'
const LEGACY = 'legacyshop0000000000001'

function dedicatedDatabase(
  $id: string,
  name: string,
  engine: NativeDedicatedEngine,
) {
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
    replicas: 1,
    syncMode: 'async',
    networkIPAllowlist: [],
    backupEnabled: true,
    pitr: true,
    pitrRetentionDays: 7,
    sqlApiEnabled: true,
    sqlApiAllowedStatements: ['SELECT'],
    error: '',
  } satisfies Partial<Models.DedicatedDatabase>
}

function branchModel(branch: MockBranch, engine: NativeDedicatedEngine) {
  return {
    ...branch,
    namespace: `branch-${branch.branchId}`,
    host: `${branch.branchId}.fra.db.appwrite.network`,
    port: engine === 'postgresql' ? 5432 : 3306,
    database: 'appwrite',
    username: 'appwrite',
    password: 'secret',
    ssl: true,
    engine,
    connectionString: '',
  }
}

type MockState = {
  databases: Record<
    NativeDedicatedEngine,
    ReturnType<typeof dedicatedDatabase>[]
  >
  branches: Record<string, MockBranch[]>
  /** Branches created but hidden from the list for this many more list calls. */
  hiddenFor: Record<string, number>
  /** Branches listed as creating for this many more list calls, then running. */
  creatingFor: Record<string, number>
  usagePerProject: boolean
  blocks: Models.Block[]
  created: { databaseId: string; body: Record<string, unknown> }[]
  deleted: { databaseId: string; branchId: string }[]
  listFails: boolean
}

function createState(): MockState {
  return {
    databases: {
      postgresql: [dedicatedDatabase(ORDERS, 'orders-prod', 'postgresql')],
      mysql: [dedicatedDatabase(LEGACY, 'legacy-shop', 'mysql')],
    },
    branches: {
      [ORDERS]: [
        {
          branchId: 'a1b2c3d4',
          branchName: 'feature-checkout',
          status: 'running',
          expiresAt: EXPIRES_AT,
        },
        {
          branchId: 'e5f6a7b8',
          branchName: 'staging',
          status: 'sleeping',
          expiresAt: null,
        },
      ],
      [LEGACY]: [],
    },
    hiddenFor: {},
    creatingFor: {},
    usagePerProject: true,
    blocks: [],
    created: [],
    deleted: [],
    listFails: false,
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

async function mockAppwriteApi(page: Page, state: MockState) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const method = request.method()
    const url = new URL(request.url())
    const apiPath = url.pathname.startsWith('/v1/')
      ? url.pathname.slice('/v1'.length)
      : undefined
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

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return method === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, {})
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
        scopes: [
          'projects.read',
          'projects.write',
          'databases.read',
          'databases.write',
        ],
      })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`)
      return json(200, plan(state.usagePerProject))
    if (apiPath === '/console/plans')
      return json(200, {
        total: 1,
        plans: { [PLAN.$id]: plan(state.usagePerProject) },
      })
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT.$id}` ||
      apiPath === `/projects/${PROJECT.$id}/console-access`
    )
      return json(200, { ...PROJECT, blocks: state.blocks })
    if (apiPath.endsWith('/stages')) return json(200, { total: 0, stages: [] })
    if (apiPath === '/console/databases')
      return json(200, { total: 0, databases: [] })
    if (
      apiPath === '/tablesdb' ||
      apiPath === '/documentsdb' ||
      apiPath === '/vectorsdb' ||
      apiPath === '/databases'
    )
      return json(200, { total: 0, databases: [] })

    for (const engine of ['postgresql', 'mysql'] as const) {
      const list = state.databases[engine]
      if (apiPath === `/${engine}`)
        return json(200, { total: list.length, databases: list })
      if (apiPath === `/${engine}/specifications`)
        return json(200, { total: 1, specifications: [SPECIFICATION] })
      const prefix = `/${engine}/`
      if (!apiPath.startsWith(prefix)) continue
      const [databaseId, ...rest] = apiPath.slice(prefix.length).split('/')
      const database = list.find((db) => db.$id === databaseId)
      if (!database)
        return json(404, { message: 'Database not found', code: 404 })
      const sub = rest.join('/')
      if (sub === '') return json(200, database)
      if (sub === 'branches') {
        const branches = state.branches[databaseId] ?? []
        if (method === 'POST') {
          const body = request.postDataJSON() as Record<string, unknown>
          state.created.push({ databaseId, body })
          const name = String(body.branchId)
          const ttl = typeof body.ttl === 'number' ? body.ttl : null
          branches.push({
            branchId: `${name.length}`.padStart(8, '0'),
            branchName: name,
            status: 'creating',
            expiresAt:
              ttl === null ? null : Math.floor(Date.now() / 1_000) + ttl,
          })
          state.branches[databaseId] = branches
          state.hiddenFor[name] = 2
          state.creatingFor[name] = 2
          return json(202, database)
        }
        if (state.listFails)
          return json(500, {
            message: 'Branches are temporarily unavailable',
            code: 500,
          })
        const visible = branches.filter((branch) => {
          const hidden = state.hiddenFor[branch.branchName] ?? 0
          if (hidden <= 0) return true
          state.hiddenFor[branch.branchName] = hidden - 1
          return false
        })
        for (const branch of visible) {
          if (branch.status !== 'creating') continue
          const creating = state.creatingFor[branch.branchName] ?? 0
          if (creating > 0) state.creatingFor[branch.branchName] = creating - 1
          else branch.status = 'running'
        }
        return json(200, {
          total: visible.length,
          branches: visible.map((branch) => branchModel(branch, engine)),
        })
      }
      if (sub.startsWith('branches/') && method === 'DELETE') {
        const branchId = sub.slice('branches/'.length)
        state.deleted.push({ databaseId, branchId })
        state.branches[databaseId] = (state.branches[databaseId] ?? []).filter(
          (branch) => branch.branchId !== branchId,
        )
        return json(202, database)
      }
      if (sub === 'backups/policies')
        return json(200, { total: 0, policies: [] })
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

function pauseDatabase(state: MockState, engine: NativeDedicatedEngine) {
  for (const database of state.databases[engine]) database.status = 'paused'
}

function branchesPath(engine: 'postgres' | 'mysql', databaseId: string) {
  return `/projects/${PROJECT.$id}/databases/${engine}/${databaseId}/branches`
}

test.describe('dedicated database branches (mocked API)', () => {
  test('lists each branch with its status, expiry and cost', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const running = page
      .getByRole('row')
      .filter({ hasText: 'feature-checkout' })
    await expect(running).toBeVisible({ timeout: 30_000 })
    await expect(running).toContainText('Running')
    await expect(running).toContainText('Storage $5.00/mo')
    await expect(running).toContainText('Compute $0.01/hour')
    await expect(running).not.toContainText('Never')

    const sleeping = page.getByRole('row').filter({ hasText: 'staging' })
    await expect(sleeping).toContainText('Sleeping')
    await expect(sleeping).toContainText('Never')
    await expect(sleeping).toContainText('No compute while sleeping')

    await expect(
      page.getByText(
        'Branch compute is $0.01 per hour, with 500 hours included per project each month.',
      ),
    ).toBeVisible()
    await expect(
      page
        .locator('#database-admin-nav')
        .getByRole('link', { name: 'Branches' }),
    ).toBeVisible()
  })

  test('shares the hour allowance across the organization on an organization-level plan', async ({
    page,
  }) => {
    const state = createState()
    state.usagePerProject = false
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    await expect(
      page.getByText(
        'Branch compute is $0.01 per hour, with 500 hours included across the organization each month.',
      ),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('included per project')).toHaveCount(0)
  })

  test('keeps polling a listed branch until it finishes creating', async ({
    page,
  }) => {
    const state = createState()
    state.branches[ORDERS].push({
      branchId: 'c9d0e1f2',
      branchName: 'preview-42',
      status: 'creating',
      expiresAt: null,
    })
    state.creatingFor['preview-42'] = 2
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const row = page.getByRole('row').filter({ hasText: 'preview-42' })
    await expect(row).toContainText('Creating', { timeout: 30_000 })
    await expect(row).toContainText('Not connectable yet')
    await expect(row).toContainText('Running', { timeout: 30_000 })
    await expect(row).toContainText('Compute $0.01/hour')
  })

  test('creates a branch that never expires and waits for it to be listed', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('mysql', LEGACY), {
      waitUntil: 'domcontentloaded',
    })
    await expect(page.getByText('No branches yet')).toBeVisible({
      timeout: 30_000,
    })

    await page.getByRole('button', { name: 'Create branch' }).first().click()
    const dialog = page.getByRole('dialog', { name: 'Create branch' })
    await expect(dialog.getByRole('button', { name: 'Never' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await dialog.getByLabel('Branch name').fill('feature-search')
    await dialog.getByRole('button', { name: 'Create branch' }).click()

    await expect.poll(() => state.created).toHaveLength(1)
    expect(state.created[0]).toEqual({
      databaseId: LEGACY,
      body: { branchId: 'feature-search' },
    })
    await expect(dialog).toBeHidden()

    const row = page.getByRole('row').filter({ hasText: 'feature-search' })
    await expect(row).toHaveCount(1)
    await expect(row).toContainText('Creating')
    await expect(row).toContainText('Not connectable yet')
    await expect(row).toContainText('Never')
    await expect.poll(() => state.hiddenFor['feature-search']).toBe(0)
    await expect(row).toHaveCount(1)
    await expect(row).toContainText('Creating')
    await expect(row).toContainText('Not connectable yet')
    await expect(row).toContainText('Running', { timeout: 30_000 })
    await expect(row).toHaveCount(1)
    await expect(row).toContainText('Never')
  })

  test('creates a branch that expires after 7 days', async ({ page }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByRole('row').filter({ hasText: 'feature-checkout' }),
    ).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Create branch' }).first().click()
    const dialog = page.getByRole('dialog', { name: 'Create branch' })
    await dialog.getByLabel('Branch name').fill('-invalid')
    await expect(
      dialog.getByRole('button', { name: 'Create branch' }),
    ).toBeDisabled()
    await dialog.getByLabel('Branch name').fill('invalid-')
    await expect(
      dialog.getByRole('button', { name: 'Create branch' }),
    ).toBeDisabled()
    await dialog.getByLabel('Branch name').fill('load-test')
    await dialog.getByRole('button', { name: '7 days' }).click()
    await dialog.getByRole('button', { name: 'Create branch' }).click()

    await expect.poll(() => state.created).toHaveLength(1)
    expect(state.created[0]).toEqual({
      databaseId: ORDERS,
      body: { branchId: 'load-test', ttl: WEEK_SECONDS },
    })
  })

  test('tells the user when a created branch never appears', async ({
    page,
  }) => {
    await page.clock.install()
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByRole('row').filter({ hasText: 'feature-checkout' }),
    ).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Create branch' }).first().click()
    const dialog = page.getByRole('dialog', { name: 'Create branch' })
    await dialog.getByLabel('Branch name').fill('lost-branch')
    await dialog.getByRole('button', { name: 'Create branch' }).click()
    await expect.poll(() => state.created).toHaveLength(1)
    state.hiddenFor['lost-branch'] = Number.MAX_SAFE_INTEGER

    const row = page.getByRole('row').filter({ hasText: 'lost-branch' })
    await expect(row).toContainText('Creating')

    await page.clock.fastForward('10:01')

    const notice = page
      .getByRole('alert')
      .filter({ hasText: 'Branch creation is taking longer than expected' })
    await expect(notice).toContainText(
      'lost-branch did not appear in the list within 10 minutes.',
    )
    await expect(row).toHaveCount(0)

    await notice.getByRole('button', { name: 'Dismiss' }).click()
    await expect(notice).toHaveCount(0)
  })

  test('deletes a branch only after confirming', async ({ page }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const row = page.getByRole('row').filter({ hasText: 'staging' })
    await row
      .getByRole('button', { name: 'Actions' })
      .click({ timeout: 30_000 })
    await page.getByRole('menuitem', { name: 'Delete' }).click()

    const dialog = page.getByRole('dialog', { name: 'Delete branch' })
    await expect(dialog).toContainText('staging')
    expect(state.deleted).toEqual([])

    await dialog.getByRole('button', { name: 'Delete' }).click()
    await expect
      .poll(() => state.deleted)
      .toEqual([{ databaseId: ORDERS, branchId: 'e5f6a7b8' }])
    await expect(dialog).toBeHidden()
    await expect(row).toHaveCount(0)
  })

  test('shows an error with a retry instead of an empty list when loading fails', async ({
    page,
  }) => {
    const state = createState()
    state.listFails = true
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Could not load branches')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByText('An error occurred on the server.', { exact: false }),
    ).toBeVisible()
    await expect(page.getByText('No branches yet')).toHaveCount(0)

    state.listFails = false
    await page.getByRole('button', { name: 'Try again' }).click()

    await expect(
      page.getByRole('row').filter({ hasText: 'feature-checkout' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('Could not load branches')).toHaveCount(0)
  })

  test('keeps listing and deleting the branches of a paused MySQL database, but not creating them', async ({
    page,
  }) => {
    const state = createState()
    pauseDatabase(state, 'mysql')
    state.branches[LEGACY].push({
      branchId: 'f3a4b5c6',
      branchName: 'reporting',
      status: 'sleeping',
      expiresAt: null,
    })
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('mysql', LEGACY), {
      waitUntil: 'domcontentloaded',
    })

    const notice = page.getByRole('alert').filter({
      hasText: 'Branches are unavailable while the database is paused',
    })
    await expect(notice).toBeVisible({ timeout: 30_000 })
    await expect(notice).toContainText(
      'You can still list and delete branches, but you cannot connect to them or wake them until the database is resumed.',
    )
    await expect(notice).toContainText(
      'MySQL also needs a running database to create a branch.',
    )
    await expect(
      page.getByRole('button', { name: 'Create branch' }).first(),
    ).toBeDisabled()

    const row = page.getByRole('row').filter({ hasText: 'reporting' })
    await row.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await page
      .getByRole('dialog', { name: 'Delete branch' })
      .getByRole('button', { name: 'Delete' })
      .click()
    await expect
      .poll(() => state.deleted)
      .toEqual([{ databaseId: LEGACY, branchId: 'f3a4b5c6' }])
    expect(state.created).toEqual([])
  })

  test('lets a paused PostgreSQL database be branched without promising a connection', async ({
    page,
  }) => {
    const state = createState()
    pauseDatabase(state, 'postgresql')
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const notice = page.getByRole('alert').filter({
      hasText: 'Branches are unavailable while the database is paused',
    })
    await expect(notice).toContainText(
      'You can still list, create and delete branches, but you cannot connect to them or wake them until the database is resumed.',
      { timeout: 30_000 },
    )
    await expect(
      page.getByRole('row').filter({ hasText: 'feature-checkout' }),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Create branch' }).first().click()
    const dialog = page.getByRole('dialog', { name: 'Create branch' })
    await expect(dialog).toContainText(
      'This database is paused. You cannot connect to the new branch until the database is resumed.',
    )
    await dialog.getByLabel('Branch name').fill('paused-copy')
    await dialog.getByRole('button', { name: 'Create branch' }).click()
    await expect.poll(() => state.created).toHaveLength(1)
    expect(state.created[0]).toEqual({
      databaseId: ORDERS,
      body: { branchId: 'paused-copy' },
    })
  })

  test('says the branches of a suspended database cannot be woken', async ({
    page,
  }) => {
    const state = createState()
    state.blocks = [
      {
        $createdAt: NOW,
        resourceType: 'databases',
        resourceId: ORDERS,
        mode: 'full',
        expiredAt: null,
      },
    ]
    await mockAppwriteApi(page, state)

    await page.goto(branchesPath('postgres', ORDERS), {
      waitUntil: 'domcontentloaded',
    })

    const notice = page.getByRole('alert').filter({
      hasText: 'Branches are unavailable while the database is suspended',
    })
    await expect(notice).toContainText(
      'Branches cannot be connected to or woken until the suspension is lifted.',
      { timeout: 30_000 },
    )
    await expect(
      page.getByRole('row').filter({ hasText: 'feature-checkout' }),
    ).toBeVisible()
    await expect(
      page.getByText('Branches are unavailable while the database is paused'),
    ).toHaveCount(0)
  })
})

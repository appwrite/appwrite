import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Capacity prompts for dedicated PostgreSQL and MySQL databases: when the last
 * 24 hours of CPU or connections show a database has outgrown its compute
 * tier, the database screens prompt an upgrade. Memory never prompts, and
 * connections are measured against the engine's own limit, not the pooler's
 * client ceiling.
 *
 * The API is mocked at the network layer so the real pages run, and the
 * assertions are made on what the page shows.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'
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

function specification(slug: string, cpu: number, enabled: boolean) {
  return {
    slug,
    name: slug,
    price: 25 * cpu,
    storageOverageRate: 0,
    bandwidthOverageRate: 0,
    replicaRate: 1,
    pitrRate: 0.2,
    cpu: cpu * 1000,
    memory: cpu * 2048,
    maxConnections: 100,
    includedStorage: 20,
    includedBandwidth: 100,
    enabled,
  }
}

const SPECIFICATIONS = [
  specification('s-2vcpu-4gb', 2, true),
  specification('s-4vcpu-8gb', 4, true),
  specification('s-8vcpu-16gb', 8, false),
]

/** What the gauges and the status probe report for a database. */
type Load = {
  /** CPU as a percent of one core, as the gauge stores it. */
  cpu: number
  /** How many of the most recent hours run at `cpu`; the rest idle at 10. */
  busyHours: number
  memory: number
  connections: number
  /** The engine's own max_connections, from the status endpoint. */
  connectionLimit: number
}

type MockDatabase = Partial<Models.DedicatedDatabase> & {
  $id: string
  name: string
  engine: 'postgresql' | 'mysql'
  load: Load
}

const QUIET: Load = {
  cpu: 10,
  busyHours: 0,
  memory: 40,
  connections: 5,
  connectionLimit: 100,
}

function dedicatedDatabase(
  $id: string,
  name: string,
  engine: 'postgresql' | 'mysql',
  specificationSlug: string,
  load: Partial<Load>,
): MockDatabase {
  const cores = Number(specificationSlug.match(/s-(\d+)vcpu/)?.[1] ?? 1)
  return {
    $id,
    $createdAt: NOW,
    $updatedAt: NOW,
    projectId: PROJECT.$id,
    name,
    api: '',
    engine,
    version: engine === 'postgresql' ? '17' : '8.4',
    specification: specificationSlug,
    hostname: `${$id}.fra.db.appwrite.network`,
    status: 'ready',
    containerStatus: 'running',
    lifecycleState: 'active',
    cpu: cores * 1000,
    memory: cores * 2048,
    storage: 20,
    replicas: 1,
    syncMode: 'async',
    networkIPAllowlist: [],
    networkMaxConnections: 100,
    backupEnabled: true,
    pitr: true,
    pitrRetentionDays: 7,
    sqlApiEnabled: true,
    sqlApiAllowedStatements: ['SELECT'],
    error: '',
    load: { ...QUIET, ...load },
  }
}

const BUSY = 'ordersprod00000000000001'
const MEMORY = 'cachewarm000000000000001'
const CROWDED = 'legacyshop0000000000001'
const POOLED = 'pooledapi00000000000001'

function createState() {
  return {
    postgres: [
      // 2 cores pegged (190% of one core) for 8 of the last 24 hours.
      dedicatedDatabase(BUSY, 'orders-prod', 'postgresql', 's-2vcpu-4gb', {
        cpu: 190,
        busyHours: 8,
      }),
      dedicatedDatabase(MEMORY, 'cache-warm', 'postgresql', 's-2vcpu-4gb', {
        memory: 100,
      }),
      // 85 busy backends against a pooler ceiling of 100, but the engine
      // allows 500, so it has headroom.
      dedicatedDatabase(POOLED, 'pooled-api', 'postgresql', 's-2vcpu-4gb', {
        connections: 85,
        connectionLimit: 500,
      }),
    ],
    // On the plan's largest tier, with connections at 85 of 100.
    mysql: [
      dedicatedDatabase(CROWDED, 'legacy-shop', 'mysql', 's-4vcpu-8gb', {
        connections: 85,
      }),
    ],
    prefs: {} as Record<string, unknown>,
  }
}

type MockState = ReturnType<typeof createState>

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

function searchParams(url: URL, name: string): string[] {
  return [...url.searchParams.entries()]
    .filter(([key]) => key === name || key.startsWith(`${name}[`))
    .map(([, value]) => value)
}

/** Hourly gauge points for the requested window, newest first. */
function gauges(url: URL, databases: readonly MockDatabase[]) {
  const resourceId = searchParams(url, 'queries')
    .map(
      (query) => JSON.parse(query) as { attribute: string; values: string[] },
    )
    .find((query) => query.attribute === 'resourceId')?.values[0]
  const database = databases.find((db) => db.$id === resourceId)
  const first =
    Math.floor(Date.parse(searchParams(url, 'startAt')[0]!) / HOUR) * HOUR
  const last =
    Math.floor(Date.parse(searchParams(url, 'endAt')[0]!) / HOUR) * HOUR
  const times: number[] = []
  for (let time = last; time >= first; time -= HOUR) times.push(time)

  const value = (metric: string, newest: number) => {
    const load = database?.load ?? QUIET
    if (metric === 'dedicatedDatabases.cpu')
      return newest < load.busyHours ? load.cpu : 10
    if (metric === 'dedicatedDatabases.memory') return load.memory
    if (metric === 'dedicatedDatabases.connections')
      return newest === 0 ? load.connections : 1
    return 0
  }

  return {
    interval: '1h',
    metrics: searchParams(url, 'metrics').map((metric) => ({
      metric,
      points: database
        ? times.map((time, newest) => ({
            time: new Date(time).toISOString(),
            value: value(metric, newest),
          }))
        : [],
    })),
  }
}

async function mockAppwriteApi(page: Page, state: MockState) {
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

    if (apiPath === '/account')
      return json(200, { ...ACCOUNT, prefs: state.prefs })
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
      return json(200, PLAN)
    if (apiPath === '/console/plans')
      return json(200, { total: 1, plans: { [PLAN.$id]: PLAN } })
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
    if (apiPath === '/usage/gauges')
      return json(200, gauges(url, [...state.postgres, ...state.mysql]))
    if (apiPath === '/usage/events')
      return json(200, { interval: '1h', metrics: [] })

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

    for (const engine of ['postgresql', 'mysql'] as const) {
      const list = engine === 'postgresql' ? state.postgres : state.mysql
      if (apiPath === `/${engine}`)
        return json(200, { total: list.length, databases: list })
      if (apiPath === `/${engine}/specifications`)
        return json(200, {
          total: SPECIFICATIONS.length,
          specifications: SPECIFICATIONS,
        })
      const prefix = `/${engine}/`
      if (!apiPath.startsWith(prefix)) continue
      const [databaseId, ...rest] = apiPath.slice(prefix.length).split('/')
      const database = list.find((db) => db.$id === databaseId)
      if (!database)
        return json(404, { message: 'Database not found', code: 404 })
      const sub = rest.join('/')
      if (sub === '') return json(200, database)
      if (sub === 'status')
        return json(200, {
          health: 'healthy',
          ready: true,
          engine,
          version: database.version,
          uptime: 86_400,
          connections: {
            current: database.load.connections,
            max: database.load.connectionLimit,
          },
          syncMode: 'async',
        })
      if (sub === 'backups/policies')
        return json(200, {
          total: 1,
          policies: [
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
        })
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

function capacityBanner(page: Page) {
  return page.getByRole('region', { name: 'Database capacity' })
}

/**
 * The status probe follows the 24 hour gauges, so once it has answered the
 * banner has everything it decides on.
 */
function statusProbe(
  page: Page,
  engine: 'postgresql' | 'mysql',
  databaseId: string,
) {
  return page.waitForResponse(
    (response) =>
      new URL(response.url()).pathname === `/v1/${engine}/${databaseId}/status`,
    { timeout: 30_000 },
  )
}

async function openDatabase(
  page: Page,
  engine: 'postgres' | 'mysql',
  databaseId: string,
) {
  await page.goto(databasePath(engine, databaseId), {
    waitUntil: 'domcontentloaded',
  })
  await expect(page.getByText('SQL editor').first()).toBeVisible({
    timeout: 30_000,
  })
}

test.describe('dedicated database capacity (mocked API)', () => {
  test('prompts a compute upgrade when the CPU stays busy', async ({
    page,
  }) => {
    await mockAppwriteApi(page, createState())
    await openDatabase(page, 'postgres', BUSY)

    const banner = capacityBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText(
      'This database is running out of compute',
    )
    await expect(banner).toContainText('CPU was at 90% or more')
    await expect(banner).not.toContainText('Connections reached')
    await expect(
      banner.getByRole('link', { name: 'Upgrade compute' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT.$id}/databases/postgres/${BUSY}/settings/compute`,
    )
  })

  test('says nothing when only memory is full', async ({ page }) => {
    await mockAppwriteApi(page, createState())
    const probed = statusProbe(page, 'postgresql', MEMORY)
    await openDatabase(page, 'postgres', MEMORY)
    await probed

    await expect(capacityBanner(page)).toHaveCount(0)
  })

  test('measures connections against the engine limit, not the pooler ceiling', async ({
    page,
  }) => {
    await mockAppwriteApi(page, createState())
    const probed = statusProbe(page, 'postgresql', POOLED)
    await openDatabase(page, 'postgres', POOLED)
    await probed

    await expect(capacityBanner(page)).toHaveCount(0)
  })

  test('prompts a plan upgrade on the plan largest tier', async ({ page }) => {
    await mockAppwriteApi(page, createState())
    await openDatabase(page, 'mysql', CROWDED)

    const banner = capacityBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await expect(banner).toContainText(
      'This database has outgrown the largest compute tier on your plan',
    )
    await expect(banner).toContainText(
      'Connections reached 80% of the database connection limit',
    )
    await expect(
      banner.getByRole('link', { name: 'Upgrade compute' }),
    ).toHaveCount(0)
    await expect(
      banner.getByRole('link', { name: 'Upgrade plan' }),
    ).toHaveAttribute('href', `/upgrade?orgId=${ORGANIZATION.$id}`)
  })

  test('follows every screen of the database and stays dismissed', async ({
    page,
  }) => {
    const state = createState()
    await mockAppwriteApi(page, state)

    await page.goto(
      `/projects/${PROJECT.$id}/databases/postgres/${BUSY}/backups`,
      { waitUntil: 'domcontentloaded' },
    )
    await expect(capacityBanner(page)).toBeVisible({ timeout: 30_000 })

    await openDatabase(page, 'postgres', BUSY)
    const banner = capacityBanner(page)
    await expect(banner).toBeVisible({ timeout: 30_000 })
    await banner.getByRole('button', { name: 'Dismiss banner' }).click()
    await expect(banner).toBeHidden()
    await expect
      .poll(() => JSON.stringify(state.prefs))
      .toContain(`dedicated-db-capacity-${BUSY}-cpu`)

    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(page.getByText('SQL editor').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(capacityBanner(page)).toHaveCount(0)
  })
})

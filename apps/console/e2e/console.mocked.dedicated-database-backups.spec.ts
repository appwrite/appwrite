import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * The backups page of dedicated MySQL and PostgreSQL databases: it follows
 * backups that are queued or running until they finish, shows each policy's
 * previous backup whatever the page of backups, keeps what a bulk delete or
 * a set of new policies got done when part of it fails, and only offers a
 * point-in-time recovery of the database it is called on.
 *
 * The API is mocked at the network layer so the real pages run, and the
 * assertions are made on what the page shows and the requests it sends.
 */

const NOW = '2026-12-01T09:30:00.000+00:00'

const SECOND = 1000
const MINUTE = 60 * SECOND
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** How often the page refetches backups while one is queued or running. */
const POLL_INTERVAL_MS = 10 * SECOND

/** An Appwrite datetime `ms` before now: the page labels backups by age. */
function ago(ms: number) {
  return new Date(Date.now() - ms).toISOString()
}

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

/** No cap on backup policies, so the hourly preset is offered too. */
const PLAN = {
  $id: 'tier-1',
  name: 'Pro',
  order: 1,
  price: 25,
  selfService: true,
  supportsDedicatedDatabases: true,
  backupPolicies: 0,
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

const ENGINES = [
  { label: 'MySQL', slug: 'mysql', api: 'mysql', version: '8.4' },
  { label: 'PostgreSQL', slug: 'postgres', api: 'postgresql', version: '17' },
] as const

type Engine = (typeof ENGINES)[number]

const DATABASE_ID = 'shopdb000000000000000001'

function dedicatedDatabase(engine: Engine) {
  return {
    $id: DATABASE_ID,
    $createdAt: NOW,
    $updatedAt: NOW,
    projectId: PROJECT.$id,
    name: 'shop',
    api: '',
    engine: engine.api,
    version: engine.version,
    specification: SPECIFICATION.slug,
    hostname: `${DATABASE_ID}.fra.db.appwrite.network`,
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

function policy(
  $id: string,
  name: string,
  schedule: string,
  retention: number,
) {
  const createdAt = ago(30 * DAY)
  return {
    $id,
    $createdAt: createdAt,
    $updatedAt: createdAt,
    name,
    schedule,
    retention,
    enabled: true,
  }
}

/** A backup taken `age` ago; without a policy it is a manual one. */
function backup(
  $id: string,
  age: number,
  policyId = '',
  status = 'completed',
): Models.DedicatedDatabaseBackup {
  const createdAt = ago(age)
  return {
    $id,
    $createdAt: createdAt,
    databaseId: DATABASE_ID,
    projectId: PROJECT.$id,
    policyId,
    trigger: policyId ? 'schedule' : 'manual',
    type: 'full',
    requestedType: 'full',
    fallbackReason: '',
    status,
    sizeBytes: 52_428_800,
    startedAt: createdAt,
    completedAt: status === 'completed' ? createdAt : null,
    verifiedAt: null,
    expiresAt: null,
    error: '',
  }
}

/** `count` manual backups an hour apart, newest first: manual-01, manual-02, … */
function manualBackups(count: number) {
  return Array.from({ length: count }, (_, index) =>
    backup(`manual-${String(index + 1).padStart(2, '0')}`, (index + 1) * HOUR),
  )
}

/** The message the API answers a delete of a backup it cannot delete with. */
function lockedBackupMessage(backupId: string) {
  return `Backup ${backupId} is being restored.`
}

const UNAVAILABLE_POLICY_MESSAGE =
  'Hourly backups are not available for this database.'

function createState(
  engine: Engine,
  seed: {
    policies?: ReturnType<typeof policy>[]
    backups?: Models.DedicatedDatabaseBackup[]
    /** Backups the API refuses to delete. */
    locked?: string[]
    /** Policy names the API refuses to create. */
    unavailablePolicies?: string[]
  } = {},
) {
  return {
    database: dedicatedDatabase(engine),
    policies: seed.policies ?? [],
    /** Newest first, as the page lists them. */
    backups: seed.backups ?? [],
    locked: new Set(seed.locked ?? []),
    unavailablePolicies: new Set(seed.unavailablePolicies ?? []),
    pitr: { earliest: ago(6 * HOUR), latest: ago(2 * MINUTE) },
    prefs: {} as Record<string, unknown>,
    /** Every read of the backups list. */
    backupReads: 0,
    /** IDs of every backup a delete was sent for. */
    deletes: [] as string[],
    /** Bodies of every policy create, including refused ones. */
    policyCreates: [] as Record<string, unknown>[],
    restorations: [] as Record<string, unknown>[],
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

/** A page of backups for the list's limit, offset and cursor queries. */
function listBackups(url: URL, backups: Models.DedicatedDatabaseBackup[]) {
  let limit = 25
  let offset = 0
  let cursor: string | null = null
  for (const [key, value] of url.searchParams) {
    if (!key.startsWith('queries[')) continue
    const query = JSON.parse(value) as { method: string; values: unknown[] }
    if (query.method === 'limit') limit = Number(query.values[0])
    if (query.method === 'offset') offset = Number(query.values[0])
    if (query.method === 'cursorAfter') cursor = String(query.values[0])
  }
  const start = cursor
    ? backups.findIndex((item) => item.$id === cursor) + 1
    : offset
  return {
    total: backups.length,
    backups: backups.slice(start, start + limit),
  }
}

async function mockAppwriteApi(page: Page, engine: Engine, state: MockState) {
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
    const offeredPlan = [PLAN].find(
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

    const database = state.database
    if (apiPath === '/console/databases') {
      return json(200, {
        total: 1,
        databases: [
          {
            $id: database.$id,
            name: database.name,
            $createdAt: NOW,
            $updatedAt: NOW,
            enabled: true,
            type: database.engine,
            status: database.status,
            engine: database.engine,
            specification: database.specification,
            replicas: database.replicas,
            error: '',
            containerStatus: database.containerStatus,
            lifecycleState: database.lifecycleState,
            policies: [],
            archives: [],
          },
        ],
      })
    }
    if (
      apiPath === '/tablesdb' ||
      apiPath === '/documentsdb' ||
      apiPath === '/vectorsdb' ||
      apiPath === '/databases' ||
      apiPath === '/mysql' ||
      apiPath === '/postgresql'
    ) {
      const databases = apiPath === `/${engine.api}` ? [database] : []
      return json(200, { total: databases.length, databases })
    }
    if (apiPath === `/${engine.api}/specifications`)
      return json(200, { total: 1, specifications: [SPECIFICATION] })

    const prefix = `/${engine.api}/${DATABASE_ID}`
    if (apiPath === prefix) return json(200, database)
    if (apiPath.startsWith(`${prefix}/`)) {
      const sub = apiPath.slice(prefix.length + 1)
      if (sub === 'backups/policies') {
        if (method === 'POST') {
          const body = request.postDataJSON() as Record<string, unknown>
          state.policyCreates.push(body)
          if (state.unavailablePolicies.has(String(body.name))) {
            return json(400, {
              message: UNAVAILABLE_POLICY_MESSAGE,
              code: 400,
              type: 'general_argument_invalid',
              version: '1.0',
            })
          }
          const created = {
            ...policy(
              String(body.policyId),
              String(body.name),
              String(body.schedule),
              Number(body.retention),
            ),
            $createdAt: new Date().toISOString(),
          }
          state.policies = [created, ...state.policies]
          return json(201, created)
        }
        return json(200, {
          total: state.policies.length,
          policies: state.policies,
        })
      }
      if (sub === 'backups') {
        state.backupReads++
        return json(200, listBackups(url, state.backups))
      }
      if (sub.startsWith('backups/') && method === 'DELETE') {
        const backupId = sub.slice('backups/'.length)
        state.deletes.push(backupId)
        if (state.locked.has(backupId)) {
          return json(409, {
            message: lockedBackupMessage(backupId),
            code: 409,
            type: 'backup_in_use',
            version: '1.0',
          })
        }
        state.backups = state.backups.filter((item) => item.$id !== backupId)
        return route.fulfill({ status: 204, headers })
      }
      if (sub === 'pitr') return json(200, state.pitr)
      if (sub === 'restorations') {
        if (method === 'POST') {
          const body = request.postDataJSON() as Record<string, unknown>
          state.restorations.push(body)
          return json(202, {
            $id: 'restore00000000000000001',
            $createdAt: new Date().toISOString(),
            $updatedAt: new Date().toISOString(),
            databaseId: DATABASE_ID,
            status: 'pending',
            ...body,
          })
        }
        return json(200, { total: 0, restorations: [] })
      }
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

/** Turns on the console's point-in-time restore before the page loads. */
async function enablePitrRestore(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { databasePitrRestore: true } }),
    )
  })
}

async function openBackups(page: Page, engine: Engine) {
  await page.goto(
    `/projects/${PROJECT.$id}/databases/${engine.slug}/${DATABASE_ID}/backups`,
    { waitUntil: 'domcontentloaded' },
  )
}

function backupRows(page: Page) {
  return page.getByRole('table').locator('tbody tr')
}

function backupRow(page: Page, backupId: string) {
  return backupRows(page).filter({ hasText: backupId })
}

/** A policy's card, by the policy name in its heading. */
function policyCard(page: Page, name: string) {
  return page
    .getByRole('heading', { level: 4, name, exact: true })
    .locator('xpath=ancestor::div[contains(@class, "rounded-lg")][1]')
}

function toast(page: Page, message: string) {
  return page.locator('[data-sonner-toast]').filter({ hasText: message })
}

/** Deletes the selected backups from the selection bar. */
async function deleteSelectedBackups(page: Page) {
  await page.getByRole('button', { name: 'Delete', exact: true }).click()
  await page
    .getByRole('dialog', { name: 'Delete backups' })
    .getByRole('button', { name: 'Delete', exact: true })
    .click()
}

for (const engine of ENGINES) {
  test.describe(`${engine.label} backups page (mocked API)`, () => {
    test('follows a running backup until it finishes', async ({ page }) => {
      const state = createState(engine, {
        policies: [policy('daily', 'Daily backup', '0 2 * * *', 7)],
        backups: [
          backup('daily-02', 2 * HOUR + 10 * MINUTE, 'daily', 'running'),
          backup('daily-01', DAY + 2 * HOUR, 'daily'),
        ],
      })
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      const running = backupRow(page, 'daily-02')
      await expect(running.getByText('Processing')).toBeVisible({
        timeout: 30_000,
      })
      const daily = policyCard(page, 'Daily backup')
      await expect(daily.getByText('1 day ago', { exact: true })).toBeVisible()

      // The backup finishes while the page is open.
      state.backups[0].status = 'completed'

      await expect(running.getByText('Complete', { exact: true })).toBeVisible({
        timeout: POLL_INTERVAL_MS + 5_000,
      })
      await expect(daily.getByText('2 hours ago', { exact: true })).toBeVisible(
        {
          timeout: POLL_INTERVAL_MS + 5_000,
        },
      )

      // With nothing queued or running, the page stops asking. Only waiting
      // out a poll interval shows that no request comes.
      const reads = state.backupReads
      await page.waitForTimeout(POLL_INTERVAL_MS + 2_000)
      expect(state.backupReads).toBe(reads)
    })

    test("shows each policy's previous backup whatever the page", async ({
      page,
    }) => {
      const hourly = Array.from({ length: 14 }, (_, index) =>
        backup(
          `hourly-${String(index + 1).padStart(2, '0')}`,
          (index + 1) * HOUR + 10 * MINUTE,
          'hourly',
        ),
      )
      const state = createState(engine, {
        policies: [
          policy('hourly', 'Hourly backup', '0 * * * *', 1),
          policy('weekly', 'Weekly backup', '0 2 * * 1', 28),
        ],
        // Twelve backups a page: the weekly one is on the second.
        backups: [...hourly, backup('weekly-01', 3 * DAY + 2 * HOUR, 'weekly')],
      })
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      await expect(backupRow(page, 'hourly-01')).toBeVisible({
        timeout: 30_000,
      })
      await expect(backupRow(page, 'weekly-01')).toHaveCount(0)
      await expect(
        policyCard(page, 'Weekly backup').getByText('3 days ago', {
          exact: true,
        }),
      ).toBeVisible()
      await expect(
        policyCard(page, 'Hourly backup').getByText('1 hour ago', {
          exact: true,
        }),
      ).toBeVisible()

      await page.getByRole('button', { name: 'Go to next page' }).click()

      await expect(backupRow(page, 'weekly-01')).toBeVisible()
      await expect(backupRow(page, 'hourly-01')).toHaveCount(0)
      await expect(
        policyCard(page, 'Hourly backup').getByText('1 hour ago', {
          exact: true,
        }),
      ).toBeVisible()
      await expect(
        policyCard(page, 'Weekly backup').getByText('3 days ago', {
          exact: true,
        }),
      ).toBeVisible()
    })

    test('keeps only the backups a bulk delete could not remove selected', async ({
      page,
    }) => {
      const state = createState(engine, {
        backups: manualBackups(3),
        locked: ['manual-02'],
      })
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      await expect(backupRow(page, 'manual-01')).toBeVisible({
        timeout: 30_000,
      })
      await page
        .getByRole('table')
        .getByRole('row')
        .first()
        .getByRole('checkbox')
        .check()
      await expect(page.getByText('3 backups selected')).toBeVisible()
      await deleteSelectedBackups(page)

      await expect(toast(page, lockedBackupMessage('manual-02'))).toBeVisible()
      await expect(backupRows(page)).toHaveCount(1)
      await expect(backupRow(page, 'manual-02')).toBeVisible()
      await expect(page.getByText('1 backup selected')).toBeVisible()
      expect([...state.deletes].sort()).toEqual([
        'manual-01',
        'manual-02',
        'manual-03',
      ])
    })

    test('moves back a page when a delete empties the last one', async ({
      page,
    }) => {
      const state = createState(engine, { backups: manualBackups(13) })
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      await expect(backupRow(page, 'manual-01')).toBeVisible({
        timeout: 30_000,
      })
      await page.getByRole('button', { name: 'Go to next page' }).click()
      await expect(backupRows(page)).toHaveCount(1)
      await backupRow(page, 'manual-13').getByRole('checkbox').check()
      await deleteSelectedBackups(page)

      await expect(toast(page, 'Backup deleted successfully')).toBeVisible()
      await expect(backupRow(page, 'manual-01')).toBeVisible()
      await expect(backupRows(page)).toHaveCount(12)
      await expect(
        page.getByRole('button', { name: 'Go to next page' }),
      ).toBeDisabled()
      expect(state.deletes).toEqual(['manual-13'])
    })

    test('keeps the policies created when another one fails', async ({
      page,
    }) => {
      const state = createState(engine, {
        backups: manualBackups(1),
        unavailablePolicies: ['Hourly backup'],
      })
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      await page
        .getByRole('button', { name: 'Create policy' })
        .click({ timeout: 30_000 })
      const dialog = page.getByRole('dialog', { name: 'Create backup policy' })
      await dialog.getByRole('checkbox', { name: /^Hourly/ }).check()
      await dialog.getByRole('checkbox', { name: /^Daily/ }).check()
      await dialog.getByRole('button', { name: 'Create', exact: true }).click()

      await expect(toast(page, UNAVAILABLE_POLICY_MESSAGE)).toBeVisible()
      await expect(dialog).toBeHidden()
      await expect(
        page.getByRole('heading', { level: 4, name: 'Daily backup' }),
      ).toBeVisible()
      await expect(
        page.getByRole('heading', { level: 4, name: 'Hourly backup' }),
      ).toHaveCount(0)
      expect(state.policyCreates.map((body) => body.name).sort()).toEqual([
        'Daily backup',
        'Hourly backup',
      ])
      expect(state.policies.map((item) => item.name)).toEqual(['Daily backup'])
    })

    test('recovers to a point in time only in place', async ({ page }) => {
      const state = createState(engine, { backups: manualBackups(1) })
      await enablePitrRestore(page)
      await mockAppwriteApi(page, engine, state)
      await openBackups(page, engine)

      await page
        .getByRole('button', { name: 'Restore PITR' })
        .click({ timeout: 30_000 })
      const dialog = page.getByRole('dialog', {
        name: 'Restore to a point in time',
      })
      await expect(dialog).toBeVisible()
      await expect(dialog.getByRole('radiogroup')).toHaveCount(0)
      await expect(dialog.getByText('Another database')).toHaveCount(0)

      await dialog.getByRole('checkbox', { name: /^I understand/ }).check()
      await dialog.getByRole('button', { name: 'Restore', exact: true }).click()

      await expect.poll(() => state.restorations).toHaveLength(1)
      const [restoration] = state.restorations
      expect(restoration).toMatchObject({ type: 'pitr' })
      expect(restoration).not.toHaveProperty('targetDatabaseId')
      const targetTime = Date.parse(String(restoration.targetTime))
      expect(targetTime).toBeGreaterThanOrEqual(Date.parse(state.pitr.earliest))
      expect(targetTime).toBeLessThanOrEqual(Date.parse(state.pitr.latest))
      await expect(dialog).toBeHidden()
    })
  })
}

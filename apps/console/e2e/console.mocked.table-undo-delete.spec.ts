import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

const UNDO_WINDOW_MS = 10_000

/**
 * Deleting a table waits a few seconds behind an undo toast: Undo keeps the
 * table, closing the toast sends the delete at once, and a page that closes
 * while one waits still sends it.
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
}

const PROJECT = {
  $id: 'proj0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Shop',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
  services: ['account', 'databases', 'tablesdb', 'project'].map(($id) => ({
    $id,
    enabled: true,
  })) as Models.Project['services'],
} satisfies Partial<Models.Project>

const DATABASE = {
  $id: 'shop00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'shop',
  enabled: true,
  type: 'tablesdb',
  policies: [],
  archives: [],
}

const COLUMN = {
  key: 'nickname',
  type: 'string',
  status: 'available',
  error: '',
  required: false,
  array: false,
  size: 128,
  default: null,
  encrypt: false,
  $createdAt: NOW,
  $updatedAt: NOW,
}

const TABLE = {
  $id: 'customers000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  $permissions: [],
  databaseId: DATABASE.$id,
  name: 'customers',
  enabled: true,
  rowSecurity: false,
  columns: [COLUMN],
  indexes: [],
  bytesMax: 0,
  bytesUsed: 0,
}

type MockState = { deletes: string[] }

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
  const tablePath = `/tablesdb/${DATABASE.$id}/tables/${TABLE.$id}`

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

    if (method === 'DELETE') {
      state.deletes.push(apiPath)
      return route.fulfill({ status: 204, headers })
    }

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return method === 'PATCH' ? json(200, ACCOUNT) : json(200, {})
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

    if (apiPath === '/console/databases' || apiPath === '/tablesdb')
      return json(200, { total: 1, databases: [DATABASE] })
    if (
      apiPath === '/documentsdb' ||
      apiPath === '/vectorsdb' ||
      apiPath === '/databases' ||
      apiPath === '/postgresql' ||
      apiPath === '/mysql'
    )
      return json(200, { total: 0, databases: [] })
    if (apiPath === `/tablesdb/${DATABASE.$id}`) return json(200, DATABASE)
    if (apiPath === `/tablesdb/${DATABASE.$id}/tables`) {
      const tables = state.deletes.includes(tablePath) ? [] : [TABLE]
      return json(200, { total: tables.length, tables })
    }
    if (apiPath === tablePath) return json(200, TABLE)
    if (apiPath === `${tablePath}/columns`)
      return json(200, { total: 1, columns: [COLUMN] })
    if (apiPath === `${tablePath}/indexes`)
      return json(200, { total: 0, indexes: [] })
    if (apiPath === `${tablePath}/rows`)
      return json(200, { total: 0, rows: [] })

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

const tablePath = `/tablesdb/${DATABASE.$id}/tables/${TABLE.$id}`
const columnsPath = `/projects/${PROJECT.$id}/databases/tablesdb/${DATABASE.$id}/tables/${TABLE.$id}/columns`

async function confirmTableDelete(page: Page) {
  await page
    .getByRole('link', { name: TABLE.name, exact: true })
    .first()
    .click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Delete' }).click()
  await page
    .getByRole('dialog', { name: 'Delete table' })
    .getByRole('button', { name: 'Delete', exact: true })
    .click()
}

function undoToast(page: Page) {
  return page.getByText(`Deleting ${TABLE.name}`)
}

test.describe('table delete undo (mocked API)', () => {
  test('undo keeps the table and sends nothing', async ({ page }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(columnsPath, { waitUntil: 'domcontentloaded' })

    await confirmTableDelete(page)
    await expect(undoToast(page)).toBeVisible()
    await expect(
      page.getByRole('link', { name: TABLE.name, exact: true }),
    ).toHaveCount(0)
    await page.getByRole('button', { name: 'Undo' }).click()

    await expect(
      page.getByRole('link', { name: TABLE.name, exact: true }).first(),
    ).toBeVisible()
    await page.waitForTimeout(UNDO_WINDOW_MS + 1_000)
    expect(state.deletes).toEqual([])
  })

  test('sends the delete when the undo window ends', async ({ page }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(columnsPath, { waitUntil: 'domcontentloaded' })

    await confirmTableDelete(page)
    await expect(undoToast(page)).toBeVisible()
    await page.waitForTimeout(UNDO_WINDOW_MS - 2_000)
    expect(state.deletes).toEqual([])

    await expect
      .poll(() => state.deletes, { timeout: 6_000 })
      .toEqual([tablePath])
  })

  test('closing the toast deletes at once', async ({ page }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(columnsPath, { waitUntil: 'domcontentloaded' })

    await confirmTableDelete(page)
    await page.getByRole('button', { name: 'Close toast' }).click()

    await expect
      .poll(() => state.deletes, { timeout: 2_000 })
      .toEqual([tablePath])
  })

  test('leaving the page during the undo window still deletes', async ({
    page,
  }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(columnsPath, { waitUntil: 'domcontentloaded' })

    await confirmTableDelete(page)
    await expect(undoToast(page)).toBeVisible()
    let prompted = false
    page.on('dialog', (dialog) => {
      prompted = dialog.type() === 'beforeunload'
      void dialog.accept()
    })
    await page.goto('about:blank')

    expect(prompted).toBe(true)
    await expect.poll(() => state.deletes).toEqual([tablePath])
  })
})

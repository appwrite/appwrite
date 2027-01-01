import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Deleting a table or a column asks for its name first, and nothing is sent
 * to the API until the typed value matches.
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
    if (apiPath === `/tablesdb/${DATABASE.$id}/tables`)
      return json(200, { total: 1, tables: [TABLE] })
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

const databasePath = `/projects/${PROJECT.$id}/databases/tablesdb/${DATABASE.$id}`

test.describe('table and column deletion (mocked API)', () => {
  test('deletes a column only after its key is typed', async ({ page }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(`${databasePath}/tables/${TABLE.$id}/columns`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .locator('tr', { hasText: COLUMN.key })
      .getByRole('button')
      .last()
      .click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()

    const dialog = page.getByRole('dialog', { name: 'Delete Column' })
    const input = dialog.getByPlaceholder('Enter column name')
    const confirm = dialog.getByRole('button', { name: 'Delete', exact: true })
    await expect(confirm).toBeDisabled()
    await input.fill('nicknam')
    await expect(confirm).toBeDisabled()
    await input.fill(COLUMN.key)
    await confirm.click()

    await expect
      .poll(() => state.deletes)
      .toEqual([
        `/tablesdb/${DATABASE.$id}/tables/${TABLE.$id}/columns/${COLUMN.key}`,
      ])
  })

  test('deletes a table only after its name is typed', async ({ page }) => {
    const state: MockState = { deletes: [] }
    await mockAppwriteApi(page, state)
    await page.goto(`${databasePath}/tables/${TABLE.$id}/columns`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByRole('link', { name: TABLE.name, exact: true })
      .first()
      .click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Delete' }).click()

    const dialog = page.getByRole('dialog', { name: 'Delete table' })
    const input = dialog.getByPlaceholder('Enter table name')
    const confirm = dialog.getByRole('button', { name: 'Delete', exact: true })
    await expect(confirm).toBeDisabled()
    await input.fill('customer')
    await expect(confirm).toBeDisabled()
    await input.fill(TABLE.name)
    await confirm.click()

    await expect
      .poll(() => state.deletes)
      .toEqual([`/tablesdb/${DATABASE.$id}/tables/${TABLE.$id}`])
  })
})

import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'

/**
 * The Sandboxes list and a sandbox's workspace.
 *
 * The list filters by status on the server. A running sandbox opens on its
 * terminal with previews beside it; a stopped one says so in place of the
 * terminal and starts from there, without reading its files or ports.
 *
 * The API is mocked at the network layer.
 */

const NOW = '2026-12-10T12:00:00.000+00:00'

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
}

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Personal projects',
  billingPlan: 'tier-0',
  billingEmail: ACCOUNT.email,
  status: 'active',
}

const PROJECT = {
  $id: 'proj0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
}

const sandbox = (
  $id: string,
  image: string,
  status: string,
  extra: Record<string, unknown> = {},
) => ({
  $id,
  $createdAt: NOW,
  $updatedAt: NOW,
  image,
  specification: 's-1vcpu-1gb',
  status,
  url: '',
  timeout: 0,
  idleTimeout: 900,
  stoppedAt: '',
  storage: 0,
  ...extra,
})

const SANDBOXES = [
  sandbox('agent-run-7f3a', 'node-22', 'ready'),
  sandbox('pr-review-2291', 'python-3.12', 'ready'),
  sandbox('demo-checkout', 'node-22', 'stopped', {
    stoppedAt: NOW,
    storage: 84_000_000,
  }),
  sandbox('broken-image-test', 'ubuntu-24.04', 'failed'),
]

const PROMPT = '\x1b[32mroot@agent-run-7f3a\x1b[0m:\x1b[34m/workspace\x1b[0m# '

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

type Query = { method: string; attribute?: string; values?: unknown[] }

function queries(url: URL): Query[] {
  return [...url.searchParams]
    .filter(([key]) => key.startsWith('queries['))
    .map(([, query]) => JSON.parse(query) as Query)
}

async function mockAppwriteApi(
  page: Page,
  created: Record<string, unknown>[] = [],
) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
  const sandboxes = SANDBOXES.map((item) => ({ ...item }))

  // Sandboxes are still behind a feature flag.
  await page.addInitScript(() => {
    localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { sandboxes: true } }),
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
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      // Updating prefs answers with the account, which keeps it verified.
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, {})
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/console/variables') return json(200, {})
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, {
        roles: ['owner'],
        scopes: ['projects.read', 'sandboxes.read', 'sandboxes.write'],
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

    if (apiPath === '/sandboxes' && request.method() === 'POST') {
      const body = request.postDataJSON()
      created.push(body)
      // Cloud gives every new sandbox the one universal image.
      const item = sandbox(
        body.sandboxId ?? 'new-sandbox',
        'universal',
        'ready',
      )
      sandboxes.push(item)
      return json(201, item)
    }
    if (apiPath === '/sandboxes') {
      const status = queries(url).find(
        (q) => q.method === 'equal' && q.attribute === 'status',
      )
      const rows = sandboxes.filter(
        (item) => !status || (status.values ?? []).includes(item.status),
      )
      return json(200, { total: rows.length, sandboxes: rows })
    }

    // Sandbox sizes follow the plan's function runtime sizes.
    if (apiPath === '/functions/specifications') {
      return json(200, {
        total: SPECIFICATIONS.length,
        specifications: SPECIFICATIONS,
      })
    }

    const [, , sandboxId, resource, , leaf] = apiPath.split('/')
    const item = sandboxes.find((s) => s.$id === sandboxId)
    if (!item) return json(404, { message: 'Sandbox not found', code: 404 })

    if (resource === undefined) return json(200, item)
    if (resource === 'forks' && request.method() === 'POST') {
      const body = request.postDataJSON()
      created.push({ ...body, source: item.$id })
      const fork = sandbox(body.forkId ?? 'new-fork', item.image, 'ready')
      sandboxes.push(fork)
      return json(201, fork)
    }
    if (resource === 'status') {
      item.status = request.postDataJSON().status
      return json(200, item)
    }
    if (resource === 'ports')
      return json(200, {
        total: 1,
        ports: [
          {
            port: 5173,
            listening: true,
            exposed: true,
            url: `https://5173-${item.$id}.fra.appwrite.run`,
          },
        ],
      })
    if (resource === 'files')
      return json(200, {
        total: 2,
        files: [
          { name: 'src', type: 'directory', size: 0 },
          { name: 'package.json', type: 'file', size: 1200 },
        ],
      })
    if (resource === 'processes' && leaf === undefined) {
      if (request.method() === 'POST')
        return json(201, {
          $id: 'process0001',
          command: '',
          pty: true,
          running: true,
          exitCode: null,
          cols: 80,
          rows: 24,
        })
      return json(204, {})
    }
    if (leaf === 'output') {
      const offset = Number(url.searchParams.get('offset') ?? 0)
      if (offset > 0) await new Promise((resolve) => setTimeout(resolve, 1000))
      return json(200, {
        data: offset > 0 ? '' : PROMPT,
        nextOffset: PROMPT.length,
        running: true,
        exitCode: null,
      })
    }
    if (leaf === 'input' || leaf === 'size') return json(204, {})

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

/** A Pro-like plan: everything up to 4 vCPU / 4 GB. */
const SPECIFICATIONS = [
  ['s-0.5vcpu-512mb', 512, 0.5, true],
  ['s-1vcpu-512mb', 512, 1, true],
  ['s-1vcpu-1gb', 1024, 1, true],
  ['s-2vcpu-2gb', 2048, 2, true],
  ['s-2vcpu-4gb', 4096, 2, true],
  ['s-4vcpu-4gb', 4096, 4, true],
  ['s-4vcpu-8gb', 8192, 4, false],
  ['s-8vcpu-4gb', 4096, 8, false],
  ['s-8vcpu-8gb', 8192, 8, false],
].map(([slug, memory, cpus, enabled]) => ({ slug, memory, cpus, enabled }))

const row = (page: Page, id: string) =>
  page.getByRole('row').filter({ hasText: id })

test.describe('sandboxes', () => {
  test('filters the list by status', async ({ page }) => {
    await mockAppwriteApi(page)
    await page.goto(`/projects/${PROJECT.$id}/sandboxes`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(row(page, 'agent-run-7f3a')).toBeVisible({ timeout: 30_000 })
    await expect(
      row(page, 'demo-checkout').getByRole('button', { name: 'Start' }),
    ).toBeVisible()

    await page.getByRole('tab', { name: 'Stopped' }).click()
    await expect(row(page, 'demo-checkout')).toBeVisible()
    await expect(row(page, 'agent-run-7f3a')).toHaveCount(0)
  })

  test('opens a running sandbox on its terminal with previews beside it', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await page.goto(`/projects/${PROJECT.$id}/sandboxes/agent-run-7f3a`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByRole('tab', { name: 'Terminal 1' })).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('region', { name: 'Terminal' }).locator('.xterm'),
    ).toBeVisible()
    await expect(
      page.getByRole('link', { name: 'Open preview' }),
    ).toHaveAttribute('href', 'https://5173-agent-run-7f3a.fra.appwrite.run')

    await page.getByRole('button', { name: 'New terminal' }).click()
    await expect(page.getByRole('tab', { name: 'Terminal 2' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
  })

  test('starts a stopped sandbox from the workspace', async ({ page }) => {
    await mockAppwriteApi(page)
    const reads: string[] = []
    page.on('request', (request) => {
      const path = new URL(request.url()).pathname
      if (/^\/v1\/sandboxes\/[^/]+\/(files|ports|processes)/.test(path))
        reads.push(path)
    })
    await page.goto(`/projects/${PROJECT.$id}/sandboxes/demo-checkout`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(
      page.getByRole('heading', { name: 'This sandbox is stopped' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page.getByRole('tab', { name: 'Files' })).toBeDisabled()
    expect(reads).toEqual([])

    await page.getByRole('button', { name: 'Start sandbox' }).click()
    await expect(page.getByRole('tab', { name: 'Terminal 1' })).toBeVisible()
  })
  test('creates a sandbox from the size picker, with no image to choose', async ({
    page,
  }) => {
    const created: Record<string, unknown>[] = []
    await mockAppwriteApi(page, created)
    await page.goto(`/projects/${PROJECT.$id}/sandboxes`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(row(page, 'agent-run-7f3a')).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Create sandbox' }).first().click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.getByLabel('Image')).toHaveCount(0)
    await dialog.getByLabel('Size').click()
    await expect(
      page.getByRole('option', { name: '8 vCPU, 8 GB' }),
    ).toHaveCount(0)
    await page.getByRole('option', { name: '4 vCPU, 4 GB' }).click()
    await expect(dialog.getByText('Need more resources?')).toBeVisible()
    await dialog.getByRole('button', { name: 'Create', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    expect(created[0]).toMatchObject({ specification: 's-4vcpu-4gb' })
    expect(created[0]).not.toHaveProperty('image')
  })

  test('forks a stopped sandbox and opens the fork', async ({ page }) => {
    const created: Record<string, unknown>[] = []
    await mockAppwriteApi(page, created)
    await page.goto(`/projects/${PROJECT.$id}/sandboxes/demo-checkout`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      page.getByRole('heading', { name: 'This sandbox is stopped' }),
    ).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Fork' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.getByText('Fork sandbox')).toBeVisible()
    await dialog.getByRole('button', { name: 'Fork', exact: true }).click()

    await expect.poll(() => created.length).toBe(1)
    expect(created[0]).toMatchObject({ source: 'demo-checkout' })
    const forkId = String(created[0].forkId)
    expect(forkId).not.toBe('')
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT.$id}/sandboxes/${forkId}$`),
    )
    await expect(page.getByRole('heading', { name: forkId })).toBeVisible()
  })
})

import type { Page, Request, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Functions have a build and a runtime specification. The create form shows
 * both in a collapsed row, and in tabs once opened, where CPU and memory
 * sliders edit the selected one; the settings pages use the same sliders for
 * one specification each. Sizes the plan does not include are locked and
 * spring back.
 */

const NOW = '2026-12-11T09:30:00.000+00:00'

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
  name: 'Acme API',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
} satisfies Partial<Models.Project>

const RUNTIMES = [
  {
    $id: 'node-22',
    key: 'node',
    name: 'Node.js',
    version: '22',
    base: 'openruntimes/node:22',
    image: 'openruntimes/node:22',
    logo: 'node.png',
    supports: ['amd64'],
  },
]

function spec(cpus: number, memory: number, enabled: boolean) {
  return { slug: `s-${cpus}vcpu-${memory}mb`, cpus, memory, enabled }
}

const BUILDS = [
  spec(2, 2048, true),
  spec(2, 4096, true),
  spec(4, 4096, false),
  spec(4, 8192, false),
]

const RUNTIME_SPECS = [
  spec(0.5, 512, true),
  spec(1, 512, true),
  spec(1, 1024, true),
  spec(2, 2048, false),
  spec(2, 4096, false),
]

const FUNCTION_ID = 'func0000000000000000001'

function func(overrides: Record<string, unknown> = {}) {
  return {
    $id: FUNCTION_ID,
    $createdAt: NOW,
    $updatedAt: NOW,
    execute: ['any'],
    name: 'Orders API',
    enabled: true,
    live: true,
    logging: true,
    runtime: 'node-22',
    deploymentId: '',
    deploymentCreatedAt: '',
    latestDeploymentId: '',
    latestDeploymentCreatedAt: '',
    latestDeploymentStatus: '',
    scopes: [],
    vars: [],
    events: [],
    schedule: '',
    timeout: 15,
    entrypoint: 'index.js',
    commands: 'npm install',
    version: 'v5',
    installationId: '',
    providerRepositoryId: '',
    providerBranch: '',
    providerRootDirectory: '',
    providerSilentMode: false,
    buildSpecification: BUILDS[0].slug,
    runtimeSpecification: RUNTIME_SPECS[0].slug,
    ...overrides,
  }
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

/** Answers every `/v1` call; records function creates and updates. */
async function mockAppwriteApi(page: Page) {
  const calls = { creates: [] as Request[], updates: [] as Request[] }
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

    if (apiPath === '/functions/specifications') {
      const list =
        url.searchParams.get('type') === 'builds' ? BUILDS : RUNTIME_SPECS
      return json(200, { total: list.length, specifications: list })
    }
    if (apiPath === '/functions/runtimes')
      return json(200, { total: RUNTIMES.length, runtimes: RUNTIMES })
    if (apiPath === '/functions/frameworks')
      return json(200, { total: 0, frameworks: [] })
    if (apiPath === '/functions/templates')
      return json(200, { total: 0, templates: [] })
    if (apiPath === '/vcs/installations')
      return json(200, { total: 0, installations: [] })
    if (apiPath === `/teams/${ORGANIZATION.$id}/memberships`)
      return json(200, { total: 0, memberships: [] })
    if (
      apiPath === '/project/variables' ||
      apiPath === `/functions/${FUNCTION_ID}/variables`
    )
      return json(200, { total: 0, variables: [] })
    if (apiPath === '/functions' && request.method() === 'POST') {
      calls.creates.push(request)
      return json(201, func(request.postDataJSON()))
    }
    if (apiPath === `/functions/${FUNCTION_ID}` && request.method() === 'PUT') {
      calls.updates.push(request)
      return json(200, func(request.postDataJSON()))
    }
    if (apiPath === `/functions/${FUNCTION_ID}`) return json(200, func())
    if (apiPath === `/functions/${FUNCTION_ID}/deployments`)
      return json(200, { total: 0, deployments: [] })
    // Stop the create flow once the function exists.
    if (apiPath === '/proxy/rules/function')
      return json(400, {
        message: 'Stopped by the test.',
        code: 400,
        type: 'general_argument_invalid',
        version: '1.0',
      })
    if (apiPath === '/console/variables')
      return json(200, { _APP_DOMAIN_FUNCTIONS: 'functions.localhost' })

    if (apiPath === '/account') return json(200, ACCOUNT)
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
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, {
        roles: ['owner'],
        scopes: ['projects.read', 'functions.read', 'functions.write'],
      })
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

  return calls
}

async function useCloudProfile(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud' }),
    )
  })
}

async function openManualCreate(page: Page) {
  await page.goto(`/projects/${PROJECT_ID}/functions/create/manual`, {
    waitUntil: 'domcontentloaded',
  })
  await expect(page.locator('#function-name')).toBeVisible({ timeout: 30_000 })
  await expect(specifications(page)).toBeVisible({ timeout: 30_000 })
}

function specifications(page: Page) {
  return page.getByRole('button', { name: /^Specifications/ })
}

async function openSpecifications(page: Page) {
  await specifications(page).click()
  await expect(tab(page, 'Build')).toBeVisible()
}

function tab(page: Page, name: 'Build' | 'Runtime') {
  return page.getByRole('tab', { name: new RegExp(`^${name}`) })
}

function slider(page: Page, name: string) {
  return page.getByRole('slider', { name, exact: true })
}

test.describe('function specifications (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useCloudProfile(page)
  })

  test('is collapsed by default and shows both choices', async ({ page }) => {
    await mockAppwriteApi(page)
    await openManualCreate(page)

    const row = specifications(page)
    await expect(row).toHaveAttribute('aria-expanded', 'false')
    await expect(row).toContainText('Build: 2 CPU · 2 GB')
    await expect(row).toContainText('Runtime: 0.5 CPU · 512 MB')
    await expect(page.getByRole('slider')).toHaveCount(0)

    await openSpecifications(page)
    await slider(page, 'Build specification memory').press('ArrowRight')
    await row.click()
    await expect(page.getByRole('slider')).toHaveCount(0)
    await expect(row).toContainText('Build: 2 CPU · 4 GB')
  })

  test('shows both specifications in the tabs and edits the selected one', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await openManualCreate(page)
    await openSpecifications(page)

    await expect(tab(page, 'Build')).toContainText('2 CPU · 2 GB')
    await expect(tab(page, 'Runtime')).toContainText('0.5 CPU · 512 MB')
    await expect(tab(page, 'Build')).toHaveAttribute('aria-selected', 'true')

    await slider(page, 'Build specification memory').press('ArrowRight')
    await expect(tab(page, 'Build')).toContainText('2 CPU · 4 GB')

    await tab(page, 'Runtime').click()
    await expect(tab(page, 'Runtime')).toHaveAttribute('aria-selected', 'true')
    await slider(page, 'Runtime specification CPU').press('ArrowRight')
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 512 MB')
    await expect(tab(page, 'Build')).toContainText('2 CPU · 4 GB')
  })

  test('snaps back from a size the plan does not include', async ({ page }) => {
    await mockAppwriteApi(page)
    await openManualCreate(page)
    await openSpecifications(page)

    await slider(page, 'Build specification CPU').press('ArrowRight')
    await expect(tab(page, 'Build')).toContainText('2 CPU · 2 GB')
    await expect(page.getByRole('status')).toHaveText(
      '4 vCPU is not included in your plan.',
    )
    await expect(page.getByText('Plan limit: 2 vCPU')).toBeVisible()
    await expect(page.getByText('Need more resources?')).toBeVisible()
  })

  test('the handle follows the pointer and settles on a stop', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await openManualCreate(page)
    await openSpecifications(page)
    await tab(page, 'Runtime').click()

    const cpu = slider(page, 'Runtime specification CPU')
    await cpu.scrollIntoViewIfNeeded()
    const track = await cpu
      .locator('xpath=ancestor::*[@data-slot="slider"]')
      .boundingBox()
    const handle = await cpu.boundingBox()
    if (!track || !handle) throw new Error('The slider is not visible')
    const y = handle.y + handle.height / 2
    const center = async () => {
      const box = await cpu.boundingBox()
      return box ? box.x + box.width / 2 : 0
    }

    await page.mouse.move(handle.x + handle.width / 2, y)
    await page.mouse.down()
    for (const part of [0.1, 0.2, 0.35]) {
      const x = track.x + track.width * part
      await page.mouse.move(x, y, { steps: 4 })
      await expect
        .poll(async () => Math.abs((await center()) - x))
        .toBeLessThan(handle.width / 2 + 1)
    }
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 512 MB')

    // Past the plan limit it gives a little, then springs back.
    await page.mouse.move(track.x + track.width, y, { steps: 6 })
    await expect(page.getByRole('status')).toHaveText(
      '2 vCPU is not included in your plan.',
    )
    expect(await center()).toBeLessThan(track.x + track.width * 0.7)
    await page.mouse.up()
    await expect(cpu).toHaveAttribute('aria-valuenow', '1')
    await expect
      .poll(async () =>
        Math.abs((await center()) - (track.x + track.width / 2)),
      )
      .toBeLessThan(3)
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 512 MB')
  })

  test('keeps every memory size in place when the CPU changes', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await openManualCreate(page)
    await openSpecifications(page)
    await tab(page, 'Runtime').click()

    const cpu = slider(page, 'Runtime specification CPU')
    const memory = slider(page, 'Runtime specification memory')
    await expect(memory).toHaveAttribute('aria-valuemax', '3')
    const panel = page.getByRole('tabpanel')
    const height = (await panel.boundingBox())?.height

    await memory.press('ArrowRight')
    await expect(page.getByRole('status')).toHaveText(
      '1 GB is not available with 0.5 vCPU.',
    )
    expect((await panel.boundingBox())?.height).toBe(height)

    await cpu.press('ArrowRight')
    await expect(memory).toHaveAttribute('aria-valuemax', '3')
    await memory.press('ArrowRight')
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 1 GB')

    // The chosen size comes back after a CPU that does not have it.
    await cpu.press('ArrowLeft')
    await expect(tab(page, 'Runtime')).toContainText('0.5 CPU · 512 MB')
    await cpu.press('ArrowRight')
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 1 GB')
  })

  test('sends both specifications on create', async ({ page }) => {
    const calls = await mockAppwriteApi(page)
    await openManualCreate(page)
    await openSpecifications(page)

    await tab(page, 'Runtime').click()
    await slider(page, 'Runtime specification CPU').press('ArrowRight')
    await slider(page, 'Runtime specification memory').press('ArrowRight')
    await expect(tab(page, 'Runtime')).toContainText('1 CPU · 1 GB')

    await page.locator('#function-name').fill('Orders API')
    await page
      .getByRole('combobox')
      .filter({ hasText: /Node\.js|Select runtime/ })
      .first()
      .click()
    await page.getByRole('option', { name: /Node\.js 22/ }).click()
    await page.locator('#domain').fill('orders-api')
    await page.locator('input[type="file"][accept*=".tar.gz"]').setInputFiles({
      name: 'code.tar.gz',
      mimeType: 'application/gzip',
      buffer: Buffer.from('not really gzip'),
    })
    const deploy = page.getByRole('button', { name: 'Create and deploy' })
    await expect(deploy).toBeEnabled({ timeout: 15_000 })
    await deploy.click()

    await expect.poll(() => calls.creates.length).toBe(1)
    const body = calls.creates[0].postDataJSON()
    expect(body.buildSpecification).toBe('s-2vcpu-2048mb')
    expect(body.runtimeSpecification).toBe('s-1vcpu-1024mb')
  })

  test('updates the runtime specification in settings', async ({ page }) => {
    const calls = await mockAppwriteApi(page)
    await page.goto(
      `/projects/${PROJECT_ID}/functions/${FUNCTION_ID}/settings/runtime`,
      { waitUntil: 'domcontentloaded' },
    )

    const cpu = slider(page, 'Runtime specification CPU')
    await expect(cpu).toBeVisible({ timeout: 30_000 })
    await cpu.press('ArrowRight')
    const card = page.locator('div.rounded-xl').filter({
      has: page.getByRole('heading', { name: 'Runtime specification' }),
    })
    await card.getByRole('button', { name: 'Update' }).click()

    await expect.poll(() => calls.updates.length).toBe(1)
    expect(calls.updates[0].postDataJSON().runtimeSpecification).toBe(
      's-1vcpu-512mb',
    )
  })
})

import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * `/blocks/apply` quick-action links from the abuse report.
 *
 * Blocking needs a console account with the `impersonator` flag, which no
 * public API can grant, so the Appwrite API is mocked at the network layer.
 */

const OPERATOR = {
  $id: 'operator0000000000001',
  name: 'Ops Operator',
  email: 'operator@appwrite.io',
  impersonator: true,
}

const PROJECT = 'abuseproject0000001'
const BLOCKED_PROJECT = 'abuseproject0000002'
const ORG = 'abuseorg00000000001'
const USER = 'abuseuser0000000001'

function userResponse(overrides: Record<string, unknown>) {
  const now = new Date().toISOString()
  return {
    $createdAt: now,
    $updatedAt: now,
    registration: now,
    status: true,
    labels: [],
    passwordUpdate: now,
    phone: '',
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: {},
    targets: [],
    accessedAt: now,
    ...overrides,
  }
}

function blockResponse(projectId: string, reason: string) {
  return {
    $createdAt: new Date().toISOString(),
    resourceType: 'projects',
    resourceId: '',
    projectId,
    projectName: 'Phishing kit',
    organizationName: 'Personal projects',
    reason,
    mode: 'full',
    expiredAt: null,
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

type Calls = { method: string; path: string; body: Record<string, unknown> }[]

async function mockAppwriteApi(page: Page, calls: Calls) {
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const headers = corsHeaders(route)
    if (request.method() === 'OPTIONS') {
      await route.fulfill({ status: 204, headers })
      return
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    const path = appwriteApiPath(request.url())
    const method = request.method()

    if (method === 'GET' && path === '/account') {
      return json(200, userResponse(OPERATOR))
    }
    if (method === 'GET' && path === '/account/prefs') return json(200, {})
    if (method === 'GET' && path === `/manager/blocks/${BLOCKED_PROJECT}`) {
      return json(200, {
        total: 1,
        blocks: [blockResponse(BLOCKED_PROJECT, 'Phishing')],
      })
    }
    if (method === 'GET' && path.startsWith('/manager/blocks/')) {
      return json(200, { total: 0, blocks: [] })
    }
    if (method !== 'GET' && path.startsWith('/manager/')) {
      const body = JSON.parse(request.postData() || '{}')
      calls.push({ method, path, body })
      if (path === '/manager/blocks') {
        return json(201, blockResponse(String(body.projectId), String(body.reason)))
      }
      if (path === '/manager/organizations/status') {
        return json(200, { $id: ORG, name: 'Personal projects', total: 1 })
      }
      if (path === '/manager/users/status') {
        return json(200, userResponse({ $id: USER, status: false }))
      }
    }
    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

test.describe('blocks apply link (mocked API)', () => {
  test('applies the linked blocks in order and skips blocked projects', async ({
    page,
  }) => {
    const calls: Calls = []
    await mockAppwriteApi(page, calls)

    const params = new URLSearchParams({
      projects: `${PROJECT},${BLOCKED_PROJECT}`,
      org: ORG,
      users: USER,
      reason: 'Phishing (abuse report)',
      ref: 'phishing',
    })
    await page.goto(`/blocks/apply?${params}`, { waitUntil: 'domcontentloaded' })

    await expect(page.getByRole('heading', { name: 'Apply blocks' })).toBeVisible()
    await expect(page.getByText('Already blocked')).toBeVisible()
    await expect(page.locator(`[id="project:${BLOCKED_PROJECT}"]`)).not.toBeChecked()
    await expect(page.getByLabel('Reason (optional)')).toHaveValue(
      'Phishing (abuse report)',
    )

    await page.getByRole('button', { name: 'Apply blocks' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toContainText('This applies 3 blocks.')
    await dialog.getByRole('button', { name: 'Apply blocks' }).click()

    await expect(page.getByText('3 blocks applied')).toBeVisible()
    expect(calls.map((c) => c.path)).toEqual([
      '/manager/blocks',
      '/manager/organizations/status',
      '/manager/users/status',
    ])
    expect(calls[0]?.body).toMatchObject({
      projectId: PROJECT,
      resourceType: 'projects',
      reason: 'Phishing (abuse report)',
    })
    expect(calls[1]?.body).toMatchObject({ teamId: ORG, status: false })
    expect(calls[2]?.body).toMatchObject({ userId: USER, status: false })
  })

  test('an empty link shows nothing to block', async ({ page }) => {
    await mockAppwriteApi(page, [])
    await page.goto('/blocks/apply', { waitUntil: 'domcontentloaded' })
    await expect(page.getByText('Nothing to block')).toBeVisible()
  })
})

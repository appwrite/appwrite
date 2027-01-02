import type { BrowserContext, Response } from '@playwright/test'
import { expect, test } from './fixtures'

// An account made on an assistant's connect screen never opens the Console,
// which is where its first organization is otherwise created.
const consent =
  '/oauth2/consent?client_id=app&redirect_uri=https://client.example/callback&state=1'

const ORGANIZATION = { $id: 'existing-org', name: 'Existing', total: 1 }

interface MockOptions {
  /** The account is already a member of an organization. */
  member?: boolean
  /**
   * The account owns a free organization made from another device after this
   * one read the list: the first list misses it and Cloud refuses a second.
   */
  elsewhere?: boolean
}

// On the context, so every tab shares one mocked server.
async function mockApi(context: BrowserContext, options: MockOptions = {}) {
  await context.addInitScript(() => {
    localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: {} }),
    )
  })
  const now = '2026-12-20T00:00:00.000Z'
  const account = {
    $id: 'assistant-user',
    $createdAt: now,
    $updatedAt: now,
    name: '',
    email: 'assistant@example.com',
    registration: now,
    status: true,
    labels: [],
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: {} as Record<string, unknown>,
  }
  const teams: Record<string, unknown>[] =
    options.member || options.elsewhere ? [ORGANIZATION] : []
  const created: Record<string, unknown>[] = []
  let stale = options.elsewhere ? 1 : 0

  await context.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const origin = new URL(String(test.info().project.use.baseURL)).origin
    const path = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === origin && !path) return route.continue()
    const headers = {
      'access-control-allow-origin': request.headers().origin ?? '*',
      'access-control-allow-credentials': 'true',
      'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
      'access-control-allow-headers':
        request.headers()['access-control-request-headers'] ?? '*',
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    // Never send requests to a real API or other external services.
    if (!path || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    if (path === '/account') return json(200, account)
    if (path === '/account/prefs' && request.method() === 'PATCH') {
      account.prefs = request.postDataJSON().prefs
      return json(200, account)
    }
    if (path.endsWith('/authorize')) return json(200, { grantId: 'grant' })
    if (path.endsWith('/grants/grant')) {
      return json(200, {
        $id: 'grant',
        $createdAt: now,
        $updatedAt: now,
        userId: account.$id,
        appId: 'app',
        scopes: ['profile'],
        resources: [],
        authorizationDetails: '',
        prompt: 'consent',
        redirectUri: 'https://client.example/callback',
        authTime: 0,
        expire: new Date(Date.now() + 600_000).toISOString(),
      })
    }
    if (path === '/apps/app') {
      return json(200, {
        $id: 'app',
        name: 'Test assistant',
        description: '',
        clientUri: 'https://client.example',
        logoUri: '',
        privacyPolicyUrl: '',
        termsUrl: '',
      })
    }
    if (path === '/organizations' || path === '/teams') {
      if (request.method() === 'POST') {
        if (options.elsewhere) {
          return json(402, {
            code: 402,
            type: 'billing_additional_resource_not_allowed',
            message: 'Only one free organization is allowed.',
          })
        }
        // Slow enough that a second tab would read the list before it lands.
        await new Promise((resolve) => setTimeout(resolve, 800))
        const body = request.postDataJSON()
        const team = { $id: body.organizationId, name: body.name, total: 1 }
        created.push(team)
        teams.push(team)
        return json(201, team)
      }
      // The list ends on a page that adds no organization.
      const after = url.searchParams
        .getAll('queries[]')
        .some((query) => query.includes('cursorAfter'))
      const shown = after || stale-- > 0 ? [] : teams
      return json(200, { total: shown.length, teams: shown })
    }
    const team = teams.find(
      (t) => path === `/organizations/${t.$id}` || path === `/teams/${t.$id}`,
    )
    if (team) return json(200, team)
    return json(404, {
      code: 404,
      type: 'general_route_not_found',
      message: 'Mock API response',
    })
  })
  return { account, created }
}

// Waits for the answer, not the request: the mock saves the prefs before it
// answers.
const isPrefsSaved = (response: Response) =>
  response.request().method() === 'PATCH' &&
  new URL(response.url()).pathname === '/v1/account/prefs'

const isOrganizationList = (response: Response) =>
  response.request().method() === 'GET' &&
  new URL(response.url()).pathname === '/v1/organizations'

test.describe('First organization on the consent screen (mocked API)', () => {
  test('an account with no organization gets one while it authorizes an app', async ({
    page,
  }) => {
    const { account, created } = await mockApi(page.context())
    const prefsSaved = page.waitForResponse(isPrefsSaved)
    await page.goto(consent)
    await expect(
      page.getByRole('heading', {
        name: 'Authorize Test assistant',
        exact: true,
      }),
    ).toBeVisible()
    await prefsSaved
    expect(created).toHaveLength(1)
    expect(created[0]?.name).toBe('Personal Projects')
    expect(account.prefs.organization).toBe(created[0]?.$id)
  })

  test('an account that has an organization does not get another', async ({
    page,
  }) => {
    const { account, created } = await mockApi(page.context(), {
      member: true,
    })
    const prefsSaved = page.waitForResponse(isPrefsSaved)
    await page.goto(consent)
    await expect(
      page.getByRole('heading', {
        name: 'Authorize Test assistant',
        exact: true,
      }),
    ).toBeVisible()
    await prefsSaved
    expect(created).toHaveLength(0)
    expect(account.prefs.organization).toBe(ORGANIZATION.$id)
  })

  test('two tabs opening the consent screen at once create one organization', async ({
    page,
  }) => {
    const context = page.context()
    const { account, created } = await mockApi(context)
    const second = await context.newPage()
    // Either tab may win the lock. The winner saves its new organization; the
    // other reads the list only after that, and finds it there.
    const prefsSaved = context.waitForEvent('response', isPrefsSaved)
    const otherSawIt = context.waitForEvent(
      'response',
      async (response) =>
        isOrganizationList(response) &&
        ((await response.json()) as { total: number }).total > 0,
    )
    await Promise.all([page.goto(consent), second.goto(consent)])
    for (const tab of [page, second]) {
      await expect(
        tab.getByRole('heading', {
          name: 'Authorize Test assistant',
          exact: true,
        }),
      ).toBeVisible()
    }
    await prefsSaved
    await otherSawIt
    expect(created).toHaveLength(1)
    expect(account.prefs.organization).toBe(created[0]?.$id)
  })

  test('a refused second free organization opens the one the account owns', async ({
    page,
  }) => {
    const { account, created } = await mockApi(page.context(), {
      elsewhere: true,
    })
    const prefsSaved = page.waitForResponse(isPrefsSaved)
    await page.goto(consent)
    await expect(
      page.getByRole('heading', {
        name: 'Authorize Test assistant',
        exact: true,
      }),
    ).toBeVisible()
    await prefsSaved
    expect(created).toHaveLength(0)
    expect(account.prefs.organization).toBe(ORGANIZATION.$id)
  })
})

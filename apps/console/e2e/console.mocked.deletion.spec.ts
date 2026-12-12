import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Account and organization deletion (mocked API).
 *
 * Nobody deletes without seeing what is lost, feedback is optional and filed
 * before the DELETE (an account has no session after it),
 * a paid organization is offered a downgrade first, and an account cannot be
 * deleted while it is the only owner of an organization that still bills.
 */

const ORG_ID = 'org-delete'
const ORG_NAME = 'Acme Delete'
const FREE_PLAN_ID = 'tier-0'
const PRO_PLAN_ID = 'tier-1'

const ACCOUNT = {
  $id: 'user-owner',
  name: 'Ola Owner',
  email: 'ola.owner@example.com',
}

const FREE_PLAN = {
  $id: FREE_PLAN_ID,
  name: 'Free',
  order: 0,
  price: 0,
  selfService: true,
}

const PRO_PLAN = {
  $id: PRO_PLAN_ID,
  name: 'Pro',
  order: 1,
  price: 15,
  selfService: true,
}

const PROJECTS = ['Alpha', 'Beta', 'Gamma'].map((name) => ({
  $id: `proj-${name.toLowerCase()}`,
  name,
  // No region: a regional subdomain would move project calls off the mocked host.
  region: 'unknown',
  teamId: ORG_ID,
}))

const OWNER_MEMBERSHIP = {
  $id: 'member-ola',
  userId: ACCOUNT.$id,
  userName: ACCOUNT.name,
  userEmail: ACCOUNT.email,
  teamId: ORG_ID,
  roles: ['owner'],
  confirm: true,
}

const DEVELOPER_MEMBERSHIP = {
  $id: 'member-bob',
  userId: 'user-bob',
  userName: 'Bob Builder',
  userEmail: 'bob@example.com',
  teamId: ORG_ID,
  roles: ['developer'],
  confirm: true,
}

type MockState = {
  deletionConflict?: { type: string; message: string }
  plan: typeof FREE_PLAN | typeof PRO_PLAN
  /** Mutating requests in the order they reached the API. */
  calls: { method: string; path: string; body?: Record<string, unknown> }[]
}

function accountResponse(): Models.User<Models.Preferences> {
  const now = new Date().toISOString()
  return {
    ...ACCOUNT,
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
  }
}

function organization(state: MockState) {
  return {
    $id: ORG_ID,
    name: ORG_NAME,
    total: 2,
    billingPlan: state.plan.$id,
    billingPlanId: state.plan.$id,
    billingPlanDetails: state.plan,
    platform: 'appwrite',
    prefs: {},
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
    'access-control-expose-headers': 'x-appwrite-session',
  }
}

/** JSON bodies, and the multipart form the Growth service always sends. */
function parseBody(
  raw: string | null,
  contentType: string,
): Record<string, unknown> | undefined {
  if (!raw) return undefined
  if (contentType.includes('multipart/form-data')) {
    const boundary = contentType.split('boundary=')[1]
    const fields: Record<string, unknown> = {}
    for (const part of raw.split(`--${boundary}`)) {
      const [head, ...rest] = part.split('\r\n\r\n')
      const name = head.split('name="')[1]?.split('"')[0]
      if (name) fields[name] = rest.join('\r\n\r\n').replace(/\r\n$/, '')
    }
    return fields
  }
  try {
    return JSON.parse(raw) as Record<string, unknown>
  } catch {
    return { raw }
  }
}

async function mockAppwriteApi(page: Page, state: MockState) {
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const method = request.method()
    const headers = corsHeaders(route)

    if (method === 'OPTIONS') {
      await route.fulfill({ status: 204, headers })
      return
    }

    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    const url = new URL(request.url())
    const path = appwriteApiPath(request.url())

    if (method !== 'GET') {
      state.calls.push({
        method,
        path,
        body: parseBody(
          request.postData(),
          request.headers()['content-type'] ?? '',
        ),
      })
    }

    // Prefs writes answer with the whole user, as the API does; anything less
    // drops `emailVerification` and sends the console to /verify-email.
    if (method === 'PATCH' && path === '/account/prefs') {
      return json(200, accountResponse())
    }
    if (method === 'POST' && path === '/account/jwts') {
      return json(201, { jwt: 'mock-jwt' })
    }
    if (method === 'POST' && path === '/growth/conversations') {
      return json(201, {})
    }
    if (
      method === 'DELETE' &&
      path === `/organizations/${ORG_ID}` &&
      state.deletionConflict
    ) {
      return json(409, { ...state.deletionConflict, code: 409, version: '1.0' })
    }
    if (method === 'DELETE') return route.fulfill({ status: 204, headers })
    if (method !== 'GET') return json(200, {})

    if (path === '/account') return json(200, accountResponse())
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/sessions') {
      return json(200, { total: 0, sessions: [] })
    }
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [organization(state)] })
    }
    if (path === `/organizations/${ORG_ID}`) {
      return json(200, organization(state))
    }
    if (path === `/organizations/${ORG_ID}/plan`) return json(200, state.plan)
    if (path === '/console/plans') {
      return json(200, { total: 2, plans: [FREE_PLAN, PRO_PLAN] })
    }
    if (path === '/projects' || path === '/organization/projects') {
      return json(200, { total: PROJECTS.length, projects: PROJECTS })
    }
    if (path === `/teams/${ORG_ID}/memberships`) {
      // The owner lookup filters on the role; everything else lists everyone.
      const ownersOnly = url.search.includes('roles')
      const memberships = ownersOnly
        ? [OWNER_MEMBERSHIP]
        : [OWNER_MEMBERSHIP, DEVELOPER_MEMBERSHIP]
      return json(200, { total: memberships.length, memberships })
    }
    if (path === `/teams/${ORG_ID}`) {
      return json(200, { $id: ORG_ID, name: ORG_NAME, total: 2, prefs: {} })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

function indexOfCall(state: MockState, method: string, path: string): number {
  return state.calls.findIndex(
    (call) => call.method === method && call.path === path,
  )
}

test.describe('organization deletion', () => {
  test('offers a downgrade and files feedback before deleting', async ({
    page,
  }) => {
    // Arrange
    const state: MockState = { plan: PRO_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    await page.goto(`/organizations/${ORG_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })

    // Act: what is lost
    await page
      .getByRole('button', { name: 'Delete organization' })
      .click({ timeout: 45_000 })
    const dialog = page.getByRole('dialog')

    // Assert
    await expect(dialog.getByText('Downgrade instead?')).toBeVisible()
    await expect(
      dialog.getByText(
        '3 projects are deleted, with all their databases, files, functions, sites, and users.',
      ),
    ).toBeVisible()
    await expect(
      dialog.getByText('All 2 members, including you, lose access.'),
    ).toBeVisible()
    await expect(
      dialog.getByText(
        'The Pro plan ends and billing for this organization stops.',
      ),
    ).toBeVisible()

    // Act: why
    await dialog.getByRole('button', { name: 'Continue' }).click()
    await expect(dialog.getByRole('radio')).toHaveCount(0)
    await dialog
      .getByLabel('Feedback')
      .fill('Pro costs more than our side project earns.')
    await dialog.getByRole('button', { name: 'Continue' }).click()

    // Act: confirm
    const remove = dialog.getByRole('button', { name: 'Delete organization' })
    await expect(remove).toBeDisabled()
    await dialog.getByRole('textbox').fill(ORG_NAME)
    await remove.click()

    // Assert: feedback reached the team first, then the organization went.
    await expect
      .poll(() => indexOfCall(state, 'DELETE', `/organizations/${ORG_ID}`))
      .toBeGreaterThan(-1)
    const feedbackIndex = indexOfCall(state, 'POST', '/growth/conversations')
    expect(feedbackIndex).toBeGreaterThan(-1)
    expect(feedbackIndex).toBeLessThan(
      indexOfCall(state, 'DELETE', `/organizations/${ORG_ID}`),
    )
    const feedback = state.calls[feedbackIndex].body ?? {}
    expect(feedback).toMatchObject({
      type: 'feedback',
      subject: 'feedback-organization-deletion',
      organizationId: ORG_ID,
    })
    expect(feedback.message).toBe('Pro costs more than our side project earns.')
  })

  for (const [type, message] of [
    [
      'domain_already_owned',
      'Resolve the transfer or move the registration for example.org before deleting this organization.',
    ],
    [
      'billing_payment_failed',
      'Resolve outstanding payment attempts before deleting this organization.',
    ],
  ]) {
    test(`handles deletion conflict ${type}`, async ({ page }) => {
      await mockAppwriteApi(page, {
        plan: FREE_PLAN,
        calls: [],
        deletionConflict: { type, message },
      })
      await page.goto(`/organizations/${ORG_ID}/settings`)
      await page.getByRole('button', { name: 'Delete organization' }).click()
      const dialog = page.getByRole('dialog')
      await dialog.getByRole('button', { name: 'Continue' }).click()
      await dialog.getByRole('button', { name: 'Continue' }).click()
      await dialog.getByRole('textbox').fill(ORG_NAME)
      const remove = dialog.getByRole('button', { name: 'Delete organization' })
      await remove.click()
      await expect(dialog.getByRole('alert')).toHaveText(message)
      const domains = dialog.getByRole('link', { name: 'View domains' })
      if (type === 'domain_already_owned') {
        await expect(remove).toBeDisabled()
        await expect(domains).toHaveAttribute(
          'href',
          `/organizations/${ORG_ID}/domains`,
        )
        await domains.click()
        await expect(page).toHaveURL(
          new RegExp(`/organizations/${ORG_ID}/domains/?$`),
        )
      } else {
        await expect(remove).toBeEnabled()
        await expect(domains).toHaveCount(0)
      }
    })
  }

  test('deletes without feedback and files none', async ({ page }) => {
    // Arrange
    const state: MockState = { plan: FREE_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    await page.goto(`/organizations/${ORG_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })

    // Act
    await page
      .getByRole('button', { name: 'Delete organization' })
      .click({ timeout: 45_000 })
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('button', { name: 'Continue' }).click()
    const next = dialog.getByRole('button', { name: 'Continue' })
    await expect(next).toBeEnabled()
    await next.click()
    await dialog.getByRole('textbox').fill(ORG_NAME)
    await dialog.getByRole('button', { name: 'Delete organization' }).click()

    // Assert
    await expect
      .poll(() => indexOfCall(state, 'DELETE', `/organizations/${ORG_ID}`))
      .toBeGreaterThan(-1)
    expect(indexOfCall(state, 'POST', '/growth/conversations')).toBe(-1)
  })

  test('downgrade instead opens the plan wizard on Free', async ({ page }) => {
    // Arrange
    const state: MockState = { plan: PRO_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    await page.goto(`/organizations/${ORG_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })

    // Act
    await page
      .getByRole('button', { name: 'Delete organization' })
      .click({ timeout: 45_000 })
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Downgrade to Free' })
      .click()

    // Assert
    await expect(page).toHaveURL(
      new RegExp(`/upgrade\\?orgId=${ORG_ID}&plan=${FREE_PLAN_ID}`),
    )
    expect(state.calls.filter((call) => call.method === 'DELETE')).toEqual([])
  })

  test('a failed project lookup on reopening never reuses the last list', async ({
    page,
  }) => {
    // Arrange
    const state: MockState = { plan: FREE_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    let failProjects = false
    await page.route(
      `${env.VITE_APPWRITE_ENDPOINT}/organization/projects?**`,
      (route) =>
        failProjects && route.request().method() === 'GET'
          ? route.abort('failed')
          : route.fallback(),
    )
    await page.goto(`/organizations/${ORG_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })
    const open = page.getByRole('button', { name: 'Delete organization' })
    const dialog = page.getByRole('dialog')
    await open.click({ timeout: 45_000 })
    await expect(
      dialog.getByText('3 projects are deleted', { exact: false }),
    ).toBeVisible()
    await dialog.getByRole('button', { name: 'Cancel' }).click()
    await expect(dialog).toHaveCount(0)

    // Act
    failProjects = true
    await open.click()

    // Assert
    await expect(
      dialog.getByText("Couldn't load this organization's projects"),
    ).toBeVisible()
    await expect(
      dialog.getByText('3 projects are deleted', { exact: false }),
    ).toHaveCount(0)
    await expect(
      dialog.getByRole('button', { name: 'Continue' }),
    ).toBeDisabled()
  })
})

test.describe('account deletion', () => {
  test('is blocked while the only owner of a paid organization', async ({
    page,
  }) => {
    // Arrange
    const state: MockState = { plan: PRO_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    await page.goto('/account', { waitUntil: 'domcontentloaded' })

    // Act
    await page
      .getByRole('button', { name: 'Delete account' })
      .click({ timeout: 45_000 })
    const dialog = page.getByRole('dialog')

    // Assert
    await expect(dialog.getByText(ORG_NAME)).toBeVisible()
    await expect(
      dialog.getByText('Keeps billing after your account is deleted.'),
    ).toBeVisible()
    await expect(
      dialog.getByText('Downgrade or delete paid organizations first'),
    ).toBeVisible()
    await expect(
      dialog.getByRole('button', { name: 'Continue' }),
    ).toBeDisabled()
  })

  test('files feedback before deleting the account', async ({ page }) => {
    // Arrange: the organization is on Free, so it no longer blocks.
    const state: MockState = { plan: FREE_PLAN, calls: [] }
    await mockAppwriteApi(page, state)
    await page.goto('/account', { waitUntil: 'domcontentloaded' })

    // Act
    await page
      .getByRole('button', { name: 'Delete account' })
      .click({ timeout: 45_000 })
    const dialog = page.getByRole('dialog')
    await expect(dialog.getByText(ORG_NAME)).toBeVisible()
    await expect(
      dialog.getByText('Keeps billing after your account is deleted.'),
    ).toHaveCount(0)
    await dialog.getByRole('button', { name: 'Continue' }).click()
    await dialog
      .getByLabel('Feedback')
      .fill('Moving everything to our own servers.')
    await dialog.getByRole('button', { name: 'Continue' }).click()
    const remove = dialog.getByRole('button', { name: 'Delete account' })
    await expect(remove).toBeDisabled()
    await dialog.getByRole('textbox').fill(ACCOUNT.email)
    await remove.click()

    // Assert
    await expect
      .poll(() => indexOfCall(state, 'DELETE', '/account'))
      .toBeGreaterThan(-1)
    const feedbackIndex = indexOfCall(state, 'POST', '/growth/conversations')
    expect(feedbackIndex).toBeGreaterThan(-1)
    expect(feedbackIndex).toBeLessThan(indexOfCall(state, 'DELETE', '/account'))
    expect(state.calls[feedbackIndex].body).toMatchObject({
      type: 'feedback',
      subject: 'feedback-account-deletion',
      message: 'Moving everything to our own servers.',
    })
  })
})

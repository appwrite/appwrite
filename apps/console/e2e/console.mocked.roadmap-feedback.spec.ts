import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * 2027 roadmap feedback (mocked API).
 *
 * The header strip asks accounts that signed up at least 90 days ago and
 * belong to an organization, on any plan. Its form files the answers as a
 * feedback conversation, and sending or dismissing hides the strip on that
 * account.
 */

const ORG_ID = 'org-roadmap'
const BANNER_ID = 'roadmap-feedback-2026-12'
/** Inside the banner's schedule, 17 Dec 2026 to 17 Jan 2027. */
const NOW = new Date('2026-12-20T12:00:00.000Z')
const DAY_MS = 24 * 60 * 60 * 1000

type Scenario = {
  /** Days between sign-up and NOW. */
  accountAgeDays: number
  billingPlan: 'tier-0' | 'tier-1' | 'tier-2'
}

type MockState = {
  prefs: Record<string, unknown>
  calls: { method: string; path: string; body?: Record<string, unknown> }[]
}

function accountResponse(
  scenario: Scenario,
  state: MockState,
): Models.User<Models.Preferences> {
  const registration = new Date(
    NOW.getTime() - scenario.accountAgeDays * DAY_MS,
  ).toISOString()
  return {
    $id: 'user-roadmap',
    name: 'Rhea Roadmap',
    email: 'rhea.roadmap@example.com',
    $createdAt: registration,
    $updatedAt: registration,
    registration,
    status: true,
    labels: [],
    passwordUpdate: registration,
    phone: '',
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: state.prefs,
    targets: [],
    accessedAt: NOW.toISOString(),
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

async function openAccount(page: Page, scenario: Scenario) {
  const state: MockState = { prefs: {}, calls: [] }
  await page.clock.setFixedTime(NOW)
  await page.addInitScript(() => {
    localStorage.setItem('screenshot:modeOpen', 'false')
  })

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

    // Prefs writes answer with the whole user, as the API does.
    if (method === 'PATCH' && path === '/account/prefs') {
      const body = parseBody(
        request.postData(),
        request.headers()['content-type'] ?? '',
      )
      state.prefs = (body?.prefs as Record<string, unknown>) ?? {}
      return json(200, accountResponse(scenario, state))
    }
    if (method === 'POST' && path === '/account/jwts') {
      return json(201, { jwt: 'mock-jwt' })
    }
    if (method === 'POST' && path === '/growth/conversations') {
      return json(201, { type: 'feedback', email: '', organizationId: ORG_ID })
    }
    if (method !== 'GET') return json(200, {})

    if (path === '/account') return json(200, accountResponse(scenario, state))
    if (path === '/account/prefs') return json(200, state.prefs)
    if (path === '/account/sessions') {
      return json(200, { total: 0, sessions: [] })
    }
    if (path === '/organizations') {
      return json(200, {
        total: 1,
        teams: [
          {
            $id: ORG_ID,
            name: 'Roadmap Labs',
            total: 1,
            billingPlan: scenario.billingPlan,
            billingPlanId: scenario.billingPlan,
            platform: 'appwrite',
            prefs: {},
          },
        ],
      })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  const organizations = page.waitForResponse(
    (response) =>
      appwriteApiPath(response.url()) === '/organizations' &&
      response.request().method() === 'GET',
  )
  await page.goto('/account', { waitUntil: 'domcontentloaded' })
  await organizations

  return state
}

function banner(page: Page) {
  return page.getByRole('region', { name: '2027 roadmap feedback' })
}

test.describe('roadmap feedback', () => {
  test('files the answers from a Pro account that signed up 90+ days ago', async ({
    page,
  }) => {
    // Arrange
    const state = await openAccount(page, {
      accountAgeDays: 120,
      billingPlan: 'tier-1',
    })

    // Act
    await banner(page)
      .getByRole('button', { name: 'Share feedback' })
      .click({ timeout: 45_000 })
    const dialog = page.getByRole('dialog')
    const submit = dialog.getByRole('button', { name: 'Submit feedback' })

    // Assert: every question is optional, but one needs an answer.
    await expect(
      dialog.getByRole('heading', { name: 'Help shape the 2027 roadmap' }),
    ).toBeVisible()
    await expect(submit).toBeDisabled()
    // The dialog focuses its first question once open; typing earlier races it.
    const useful = dialog.getByLabel(
      'What in Appwrite was most useful to you in 2026?',
    )
    await expect(useful).toBeFocused()

    // Act
    await useful.fill('Sites and the CLI.')
    await dialog
      .getByLabel(
        'If we could build or fix one thing in 2027, what should it be?',
      )
      .fill('Read replicas for TablesDB.')
    await submit.click()

    // Assert: the answers reached the team as one feedback conversation.
    await expect(dialog.getByText('Thank you!')).toBeVisible()
    const feedback = state.calls.find(
      (call) => call.method === 'POST' && call.path === '/growth/conversations',
    )
    expect(feedback?.body).toMatchObject({
      type: 'feedback',
      subject: 'feedback-roadmap-2027',
      organizationId: ORG_ID,
    })
    // Multipart form fields carry line breaks as CRLF.
    expect(String(feedback?.body?.message).replaceAll('\r\n', '\n')).toBe(
      [
        '[2027 roadmap feedback]',
        'Most useful in 2026:\nSites and the CLI.',
        'Missing or harder than it should be:\nNo answer',
        'One thing to build or fix in 2027:\nRead replicas for TablesDB.',
      ].join('\n\n'),
    )
    expect(JSON.parse(String(feedback?.body?.attributes))).toMatchObject({
      source: 'roadmap-2027',
      route: '/account',
    })

    // Assert: the strip is gone for good on this account.
    await expect(banner(page)).toHaveCount(0)
    await expect
      .poll(() => state.prefs['console.dismissedBanners'])
      .toContain(BANNER_ID)
  })

  test('dismissing the strip hides it for good', async ({ page }) => {
    // Arrange
    const state = await openAccount(page, {
      accountAgeDays: 120,
      billingPlan: 'tier-1',
    })

    // Act
    await banner(page)
      .getByRole('button', { name: 'Dismiss banner' })
      .click({ timeout: 45_000 })

    // Assert
    await expect(banner(page)).toHaveCount(0)
    await expect
      .poll(() => state.prefs['console.dismissedBanners'])
      .toContain(BANNER_ID)
    expect(
      state.calls.some((call) => call.path === '/growth/conversations'),
    ).toBe(false)
  })

  for (const [plan, billingPlan] of [
    ['Free', 'tier-0'],
    ['Scale', 'tier-2'],
  ] as const) {
    test(`asks a ${plan} account that signed up 90+ days ago`, async ({
      page,
    }) => {
      // Arrange
      await openAccount(page, { accountAgeDays: 400, billingPlan })

      // Assert
      await expect(
        banner(page).getByRole('button', { name: 'Share feedback' }),
      ).toBeVisible({ timeout: 45_000 })
    })
  }

  for (const [plan, billingPlan] of [
    ['Free', 'tier-0'],
    ['Pro', 'tier-1'],
  ] as const) {
    test(`does not ask a ${plan} account that signed up under 90 days ago`, async ({
      page,
    }) => {
      // Arrange
      await openAccount(page, { accountAgeDays: 60, billingPlan })

      // Act: give the audience check time to settle after the account arrives.
      await page.waitForTimeout(1_500)

      // Assert
      await expect(banner(page)).toHaveCount(0)
    })
  }
})

import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'

const EMAIL = 'walter@example.com'
const REFUSED =
  "This password was leaked from another website, so it isn't safe to use. Choose a different one."

const now = '2026-12-28T00:00:00.000Z'
const account = {
  $id: 'breached-user',
  $createdAt: now,
  $updatedAt: now,
  name: 'Walter',
  email: EMAIL,
  registration: now,
  status: true,
  labels: [],
  passwordUpdate: now,
  passwordPwned: true,
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: now,
}

type Answer = { status: number; body?: unknown }

const breached: Answer = {
  status: 400,
  body: { code: 400, type: 'password_pwned', message: 'Breached (API)' },
}

/** Answers the listed `METHOD /path` calls and returns the bodies they were sent. */
async function mockApi(
  page: Page,
  answers: Record<string, Answer>,
  signedIn = false,
) {
  const sent: { call: string; body: Record<string, unknown> }[] = []
  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()
    const headers = {
      'access-control-allow-origin': request.headers().origin ?? '*',
      'access-control-allow-credentials': 'true',
      'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
      'access-control-allow-headers':
        request.headers()['access-control-request-headers'] ?? '*',
    }
    if (request.method() === 'OPTIONS' || !apiPath) {
      return route.fulfill({ status: 204, headers })
    }
    const call = `${request.method()} ${apiPath}`
    let answer = answers[call]
    if (answer) {
      sent.push({ call, body: request.postDataJSON() })
    } else if (call === 'GET /account' && signedIn) {
      answer = { status: 200, body: account }
    } else {
      const code = apiPath === '/account' ? 401 : 404
      answer = {
        status: code,
        body: { code, type: 'general_mock', message: 'Mock API response' },
      }
    }
    return route.fulfill({
      status: answer.status,
      headers: { ...headers, 'content-type': 'application/json' },
      body: JSON.stringify(answer.body ?? {}),
    })
  })
  return sent
}

test.describe('Breached passwords (mocked API)', () => {
  test('a refused sign-in leads to a recovery email in one click', async ({
    page,
  }) => {
    const sent = await mockApi(page, {
      'POST /account/sessions/email': {
        status: 412,
        body: {
          code: 412,
          type: 'user_password_reset_required',
          message: 'The current user requires a password reset.',
        },
      },
      'POST /account/recovery': { status: 201, body: { $id: 'token' } },
    })
    await page.goto('/sign-in')
    await page.getByLabel('Email').fill(EMAIL)
    await page.getByRole('textbox', { name: 'Password' }).fill('breached-one')
    await page.getByRole('button', { name: 'Sign in', exact: true }).click()

    await expect(
      page.getByRole('heading', {
        name: 'Your password is no longer safe',
      }),
    ).toBeVisible()
    await expect(page.getByLabel('Email')).toHaveValue(EMAIL)
    await page.getByRole('button', { name: 'Send recovery link' }).click()

    await expect(
      page.getByRole('heading', { name: 'Check your email' }),
    ).toBeVisible()
    expect(sent.at(-1)).toEqual({
      call: 'POST /account/recovery',
      body: { email: EMAIL, url: new URL('/reset', page.url()).href },
    })
  })

  test('sign-up shows a breached password on the field', async ({ page }) => {
    const sent = await mockApi(page, { 'POST /account': breached })
    await page.goto('/sign-up')
    await page.getByLabel('Name').fill('Walter')
    await page.getByLabel('Email').fill(EMAIL)
    const password = page.getByRole('textbox', { name: 'Password' })
    const submit = page.getByRole('button', { name: 'Sign up', exact: true })
    await password.fill('breached-one')
    await submit.click()
    await expect(page.getByText(REFUSED)).toBeVisible()
    await expect(password).toBeFocused()

    // Typing clears the message, and a second breached password brings it back.
    await password.fill('breached-two')
    await expect(page.getByText(REFUSED)).toBeHidden()
    await submit.click()
    await expect(page.getByText(REFUSED)).toBeVisible()
    expect(sent).toHaveLength(2)
  })

  test('a password reset shows a breached password on the field', async ({
    page,
  }) => {
    await mockApi(page, { 'PUT /account/recovery': breached })
    await page.goto('/reset?userId=breached-user&secret=recovery-secret')
    await page.getByLabel('New Password').fill('breached-one')
    await page.getByLabel('Confirm Password').fill('breached-one')
    await page.getByRole('button', { name: 'Reset password' }).click()
    await expect(page.getByText(REFUSED)).toBeVisible()
    await expect(page.getByLabel('New Password')).toBeFocused()
  })

  test('a password change shows a breached password on the field', async ({
    page,
  }) => {
    await mockApi(
      page,
      {
        'PATCH /account/password': breached,
        'GET /account/identities': {
          status: 200,
          body: { total: 0, identities: [] },
        },
        'GET /account/mfa/factors': {
          status: 200,
          body: { totp: false, phone: false, email: true, recoveryCode: false },
        },
      },
      true,
    )
    await page.goto('/account/security')
    await page.getByLabel('Current password').fill('breached-one')
    await page.getByLabel('New password').fill('breached-two')
    await page
      .locator('[data-card-id="password"]')
      .getByRole('button', { name: 'Update' })
      .click()
    await expect(page.getByText(REFUSED)).toBeVisible()
    await page.getByLabel('New password').fill('a better one')
    await expect(page.getByText(REFUSED)).toBeHidden()
  })
})

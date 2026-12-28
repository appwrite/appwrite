import type { Models } from '@appwrite.io/console'
import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'

const PASSWORD = 'verify-test-password'

/**
 * An unverified account on the verify-email page, with every verification
 * email the page requests counted and the address it went to recorded.
 */
async function mockUnverifiedAccount(page: Page) {
  const sent = { count: 0, to: [] as string[] }
  const now = '2026-11-17T00:00:00.000Z'
  const account: Models.User<Models.Preferences> = {
    $id: 'verify-test-user',
    $createdAt: now,
    $updatedAt: now,
    name: 'Verify Test',
    email: 'verify@example.com',
    registration: now,
    status: true,
    labels: [],
    passwordUpdate: now,
    phone: '',
    emailVerification: false,
    phoneVerification: false,
    mfa: false,
    prefs: {},
    targets: [],
    accessedAt: now,
  }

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
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (apiPath === '/account' && request.method() === 'GET') {
      return json(200, account)
    }
    if (
      apiPath === '/account/verifications/email' &&
      request.method() === 'POST'
    ) {
      sent.count += 1
      sent.to.push(account.email)
      const token: Models.Token = {
        $id: `token-${sent.count}`,
        $createdAt: now,
        userId: account.$id,
        secret: '',
        expire: now,
        phrase: '',
      }
      return json(201, token)
    }
    if (apiPath === '/account/email' && request.method() === 'PATCH') {
      const body = request.postDataJSON() as { email: string; password: string }
      if (body.password !== PASSWORD) {
        return json(401, {
          code: 401,
          type: 'user_invalid_credentials',
          message: 'Invalid credentials. Please check the email and password.',
        })
      }
      account.email = body.email
      return json(200, account)
    }
    return json(404, {
      code: 404,
      type: 'general_route_not_found',
      message: 'Mock API response',
    })
  })

  return sent
}

test.describe('verify email', () => {
  test('sends one email, then waits a minute between resends', async ({
    page,
  }) => {
    await page.clock.install()
    const sent = await mockUnverifiedAccount(page)

    // Arrange: sign-up lands here, and the page mails the link by itself.
    await page.goto('/verify-email')
    await expect.poll(() => sent.count).toBe(1)

    const waiting = page.getByRole('button', { name: /Resend email in \d+s/ })
    await expect(waiting).toBeDisabled()

    // Act: spam the button, as in the report.
    for (let i = 0; i < 10; i++) {
      await waiting.click({ force: true })
    }

    // Assert: still one email.
    expect(sent.count).toBe(1)

    // A reload neither mails another link nor resets the wait.
    await page.reload()
    await expect(waiting).toBeDisabled()
    expect(sent.count).toBe(1)

    // After a minute the button sends exactly one more email.
    await page.clock.fastForward('01:01')
    const resend = page.getByRole('button', {
      name: 'Resend verification email',
    })
    await expect(resend).toBeEnabled()
    await resend.click()
    await expect.poll(() => sent.count).toBe(2)
    await expect(waiting).toBeDisabled()
  })

  test('keeps the change email form open when the password is wrong', async ({
    page,
  }) => {
    const sent = await mockUnverifiedAccount(page)
    await page.goto('/verify-email')
    await expect.poll(() => sent.count).toBe(1)

    // The lazy notification region must mount before the mock responds.
    await expect(
      page.getByRole('region', { name: 'Notifications' }),
    ).toBeAttached()

    // Act: try to move the account with the wrong password.
    await page.getByRole('button', { name: 'Change email' }).click()
    await page.getByLabel('Email').fill('right@example.com')
    await page.getByLabel('Password').fill('wrong-password')
    await page.getByRole('button', { name: 'Update email' }).click()

    // Assert: the error shows, the form stays, and no link is sent.
    await expect(page.getByText('Invalid credentials')).toBeVisible()
    await expect(
      page.getByRole('heading', { name: 'Change your email' }),
    ).toBeVisible()
    expect(sent.count).toBe(1)
  })

  test('moves the account to a new email and mails the link there', async ({
    page,
  }) => {
    const sent = await mockUnverifiedAccount(page)
    await page.goto('/verify-email')
    await expect.poll(() => sent.count).toBe(1)

    // Act: fix the address with the right password.
    await page.getByRole('button', { name: 'Change email' }).click()
    await page.getByLabel('Email').fill('right@example.com')
    await page.getByLabel('Password').fill(PASSWORD)
    await page.getByRole('button', { name: 'Update email' }).click()

    // Assert: back on the verify card, signed in as the new address, with a
    // fresh link sent there even though the first one went out moments ago.
    await expect(
      page.getByRole('heading', { name: 'Verify your email' }),
    ).toBeVisible()
    await expect(page.getByText('right@example.com')).toBeVisible()
    await expect
      .poll(() => sent.to)
      .toEqual(['verify@example.com', 'right@example.com'])
  })
})

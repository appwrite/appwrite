import { expect, test, type Page } from '@playwright/test'

const HOME_TITLE = /open-source cloud for developers and agents/

function mockAccount(page: Page, signedIn: boolean) {
  return page.route('**/v1/account', (route) =>
    signedIn
      ? route.fulfill({
          status: 200,
          contentType: 'application/json',
          body: JSON.stringify({
            $id: 'user-1',
            $createdAt: '2026-01-01T00:00:00.000+00:00',
            $updatedAt: '2026-01-01T00:00:00.000+00:00',
            name: 'Test User',
            email: 'user@example.com',
            emailVerification: true,
            status: true,
            labels: [],
            prefs: {},
          }),
        })
      : route.fulfill({
          status: 401,
          contentType: 'application/json',
          body: JSON.stringify({
            code: 401,
            type: 'general_unauthorized_scope',
            message: 'Session expired',
          }),
        }),
  )
}

// `/` is the server-rendered homepage whether or not a session cookie comes
// with the request, so an expired session costs nothing.
test('expired session reaches the homepage from the root', async ({
  context,
  page,
  baseURL,
}) => {
  await context.addCookies([
    { name: 'a_session_console', value: 'expired-session', url: baseURL! },
  ])
  await mockAccount(page, false)
  await page.goto('/')
  await expect(page).toHaveURL(new URL('/', baseURL).href)
  await expect(page).toHaveTitle(HOME_TITLE)
})

test('a session cookie still gets the homepage rendered by the server', async ({
  request,
}) => {
  const response = await request.get('/', {
    headers: { cookie: 'a_session_console=some-session' },
    maxRedirects: 0,
  })
  expect(response.status()).toBe(200)
  const html = await response.text()
  // The document carries the page itself, not an empty client-rendered shell.
  expect(html).toMatch(HOME_TITLE)
  expect(html).toContain('<h1')
})

test('a signed-in visitor stays on the homepage and is offered the Console', async ({
  context,
  page,
  baseURL,
}) => {
  await context.addCookies([
    { name: 'a_session_console', value: 'some-session', url: baseURL! },
  ])
  await mockAccount(page, true)
  await page.goto('/')
  await expect(page).toHaveTitle(HOME_TITLE)
  await expect(
    page
      .getByRole('banner')
      .getByRole('link', { name: 'Console', exact: true }),
  ).toBeVisible()
  await expect(page).toHaveURL(new URL('/', baseURL).href)
})

test('the Console entry sends a guest to sign in', async ({ page }) => {
  await mockAccount(page, false)
  await page.goto('/console')
  await expect(page).toHaveURL(/\/sign-in/)
})

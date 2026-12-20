import { expect, test } from '@playwright/test'

// A route chunk that fails to load must reject with its load error. Cancelling
// `vite:preloadError` makes Vite resolve the import to undefined instead, and
// the route crashes reading its exports behind a generic error page.
test('a route chunk that fails to load keeps its load error', async ({
  page,
}) => {
  await page.goto('/sign-in')
  const signUp = page.locator('a[href="/sign-up"]').first()
  await expect(signUp).toBeVisible()

  await page.evaluate(() => {
    const cancelled: boolean[] = []
    Object.assign(window, { preloadErrorsCancelled: cancelled })
    window.addEventListener('vite:preloadError', (event) => {
      // Read after every listener has run.
      setTimeout(() => cancelled.push(event.defaultPrevented), 0)
    })
  })
  // The connection drops for module loads; fetch() still reaches the chunk.
  await page.route('**/assets/sign-up-*.js', (route) =>
    route.request().resourceType() === 'script'
      ? route.abort('internetdisconnected')
      : route.continue(),
  )

  await signUp.click()

  await expect(
    page.getByRole('heading', { name: 'Update available' }),
  ).toBeVisible()
  const cancelled = await page.evaluate(
    () =>
      (window as unknown as { preloadErrorsCancelled: boolean[] })
        .preloadErrorsCancelled,
  )
  expect(cancelled.length).toBeGreaterThan(0)
  expect(cancelled).not.toContain(true)
})

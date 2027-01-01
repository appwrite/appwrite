import { expect, test } from '@playwright/test'

// React renders the whole document, so a script that fails to load must not
// take the server-rendered page with it: search engines skip scripts, and index
// whatever is left. `/` is not server-rendered on localhost, so these use pages
// that are.
const failures = [
  { path: '/pricing', name: 'the toaster', script: 'sonner' },
  { path: '/pricing', name: 'the route tree', script: 'routeTree.gen' },
  { path: '/pricing', name: 'the layout', script: '_marketing' },
  { path: '/docs', name: 'the toaster', script: 'sonner' },
  { path: '/docs', name: 'the route tree', script: 'routeTree.gen' },
  { path: '/docs', name: 'the layout', script: 'DocsMarketingSiteLayout' },
]

for (const { path, name, script } of failures) {
  test(`${path} keeps its content when ${name} fails to load`, async ({
    page,
  }) => {
    let failed = 0
    await page.route(`**/assets/${script}-*.js`, (route) => {
      failed += 1
      return route.abort('failed')
    })

    await page.goto(path)
    await expect.poll(() => failed).toBeGreaterThan(0)
    await page.waitForLoadState('networkidle')

    await expect(page).toHaveTitle(/Appwrite/)
    await expect(page.locator('h1').first()).toBeVisible()
    await expect(page.getByText('Something went wrong!')).toHaveCount(0)
    await expect(page.getByText('Update available')).toHaveCount(0)
  })
}

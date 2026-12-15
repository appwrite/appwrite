import type { Locator, Page } from '@playwright/test'
import {
  DISTRIBUTION_IDS,
  distributionPath,
  expect,
  mockDistributionApi,
  screenshot,
  test,
} from './fixtures/distribution'
import {
  LISTING_IDS,
  mockDistributionListings,
  type ListingRequest,
} from './fixtures/distribution-listings'

const SHOP = DISTRIBUTION_IDS.apps.shop
const FIELD_NOTES = DISTRIBUTION_IDS.apps.fieldNotes

const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
  'base64',
)

function listingsPath(appId: string = SHOP, listingId?: string): string {
  return distributionPath(
    `/${appId}/listings${listingId ? `/${listingId}` : ''}`,
  )
}

function findRequest(
  requests: ListingRequest[],
  method: string,
  path: string,
): ListingRequest | undefined {
  return requests.find(
    (request) => request.method === method && request.path === path,
  )
}

async function choose(page: Page, trigger: string, option: string | RegExp) {
  await page.locator(trigger).click()
  await page
    .getByRole('option', { name: option, exact: typeof option === 'string' })
    .click()
  await expect(page.getByRole('listbox')).toBeHidden()
}

async function screenshotWholePage(page: Page, name: string) {
  const viewport = page.viewportSize()
  await page.setViewportSize({ width: viewport?.width ?? 1920, height: 2000 })
  await screenshot(page, name)
  if (viewport) await page.setViewportSize(viewport)
}

async function expectTooltip(button: Locator, text: string) {
  const page = button.page()
  const tooltip = page.getByRole('tooltip', { name: text })
  await expect(button).toBeDisabled()
  await button.locator('..').hover()
  await expect(tooltip).toBeAttached()
  await page.mouse.move(0, 0)
  await page.keyboard.press('Escape')
  await expect(tooltip).toHaveCount(0)
}

test.describe('distribution listings', () => {
  test('lists listings in a tab of the app', async ({ page }) => {
    await mockDistributionApi(page)
    await mockDistributionListings(page)
    await page.goto(distributionPath(`/${SHOP}/targets`))

    await page.getByRole('tab', { name: 'Listings', exact: true }).click()
    await expect(page).toHaveURL(new RegExp(`${listingsPath()}$`))

    const rows = page.locator('[data-testid^="listing-listing"]')
    await expect(rows).toHaveCount(3)
    await expect(rows.nth(0)).toContainText('Android')
    await expect(rows.nth(0)).toContainText('en-US')
    await expect(rows.nth(1)).toContainText('ja-JP')
    await expect(rows.nth(2)).toContainText('iOS')

    const android = page.getByTestId(`listing-${LISTING_IDS.shopAndroid}`)
    await expect(android.getByRole('cell').nth(2)).toHaveText('4')
    await expect(android.getByRole('cell').nth(3)).toHaveText('2')
    await screenshot(page, 'distribution-listings.png')

    await android.click()
    await expect(page).toHaveURL(
      new RegExp(`${listingsPath(SHOP, LISTING_IDS.shopAndroid)}$`),
    )
    await expect(page.getByTestId('listing-summary')).toContainText('Android')
    await expect(page).toHaveTitle(/^Android en-US · Distribution/)
    await expect(page.getByLabel('Short description')).toHaveValue(
      'Shop the Acme catalog.',
    )
    await expect(
      page.getByTestId('screenshot-set-phoneScreenshots'),
    ).toContainText('Phone screenshots')
    await expect(page.getByTestId('screenshot-set-icon')).toContainText(
      'App icon',
    )
    await screenshotWholePage(page, 'distribution-listing.png')
  })

  test('shows an empty state before the first listing', async ({ page }) => {
    await mockDistributionApi(page)
    await mockDistributionListings(page, { listings: [] })
    await page.goto(listingsPath())

    await expect(page.getByText('No listings yet')).toBeVisible()
    await expect(
      page.getByRole('button', { name: 'Create listing' }),
    ).toBeEnabled()
    await screenshot(page, 'distribution-listings-empty.png')
  })

  test('creates a listing for a platform the app targets', async ({ page }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page, { listings: [] })
    await page.goto(listingsPath(FIELD_NOTES))

    await page.getByRole('button', { name: 'Create listing' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.locator('#create-listing-platform')).toBeDisabled()
    await expect(dialog.locator('#create-listing-platform')).toHaveText(
      /Android/,
    )
    await expect(dialog.getByLabel('Subtitle')).toHaveCount(0)
    await dialog.getByLabel('Locale').fill('de-DE')
    await dialog.getByLabel('Name').fill('Feldnotizen')
    await dialog.getByLabel('Short description').fill('Notizen im Feld.')
    await dialog.getByRole('button', { name: 'Create', exact: true }).click()
    await expect(dialog).toBeHidden()

    const created = findRequest(
      mock.requests,
      'POST',
      `/distribution/apps/${FIELD_NOTES}/listings`,
    )
    expect(created?.body).toMatchObject({
      platform: 'android',
      locale: 'de-DE',
      fields: { name: 'Feldnotizen', shortDescription: 'Notizen im Feld.' },
    })
    expect(Object.keys(created?.body.fields ?? {})).toEqual([
      'name',
      'shortDescription',
    ])
    const listingId = String(created?.body.listingId)
    await expect(page).toHaveURL(
      new RegExp(`${listingsPath(FIELD_NOTES, listingId)}$`),
    )
    await expect(page.getByLabel('Name')).toHaveValue('Feldnotizen')
  })

  test('offers both platforms when the app targets both', async ({ page }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath())

    await page.getByRole('button', { name: 'Create listing' }).click()
    const dialog = page.getByRole('dialog')
    await choose(page, '#create-listing-platform', /iOS/)
    await expect(dialog.getByLabel('Subtitle')).toBeVisible()
    await expect(dialog.getByLabel('Short description')).toHaveCount(0)
    await expect(dialog.getByLabel('Support URL')).toHaveAttribute(
      'type',
      'text',
    )
    await expect(dialog.getByLabel('Support URL')).toHaveAttribute(
      'inputmode',
      'url',
    )
    await dialog.getByLabel('Locale').fill(' en-US ')
    await dialog.getByRole('button', { name: 'Create', exact: true }).click()

    await expect(
      page.getByText(
        'A listing with this ID, or for this platform and locale, already exists.',
      ),
    ).toBeVisible()
    await expect(dialog).toBeVisible()
    expect(
      findRequest(mock.requests, 'POST', `/distribution/apps/${SHOP}/listings`)
        ?.body,
    ).toMatchObject({ platform: 'ios', locale: 'en-US', fields: {} })
  })

  test('updates the store text and keeps the untouched fields', async ({
    page,
  }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath(SHOP, LISTING_IDS.shopAndroid))

    const card = page.getByTestId('listing-text')
    const update = card.getByRole('button', { name: 'Update' })
    await expect(update).toBeDisabled()

    await card.getByLabel('Short description').fill('Shop Acme on the go.')
    await card.getByLabel('Description', { exact: true }).fill('')
    await expect(update).toBeEnabled()
    await update.click()
    await expect(page.getByText('Listing updated')).toBeVisible()

    const patch = findRequest(
      mock.requests,
      'PATCH',
      `/distribution/apps/${SHOP}/listings/${LISTING_IDS.shopAndroid}`,
    )
    expect(patch?.body).toEqual({
      fields: { name: 'Acme Shop', shortDescription: 'Shop Acme on the go.' },
    })
    await expect(update).toBeDisabled()
    await expect(page.getByTestId('listing-summary')).toContainText(
      'Revision 5',
    )
  })

  test('deletes a listing from its row', async ({ page }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath())

    const row = page.getByTestId(`listing-${LISTING_IDS.shopIos}`)
    await row.getByRole('button', { name: /Actions for/ }).click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toContainText('iOS en-US')
    await dialog.getByRole('button', { name: 'Delete', exact: true }).click()

    await expect(row).toHaveCount(0)
    await expect(page.locator('[data-testid^="listing-listing"]')).toHaveCount(
      2,
    )
    expect(
      findRequest(
        mock.requests,
        'DELETE',
        `/distribution/apps/${SHOP}/listings/${LISTING_IDS.shopIos}`,
      ),
    ).toBeDefined()
  })

  test('deletes a listing from its page', async ({ page }) => {
    await mockDistributionApi(page)
    await mockDistributionListings(page)
    await page.goto(listingsPath(SHOP, LISTING_IDS.shopAndroidJapanese))

    await page
      .getByTestId('listing-delete')
      .getByRole('button', { name: 'Delete listing' })
      .click()
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Delete', exact: true })
      .click()

    await expect(page).toHaveURL(new RegExp(`${listingsPath()}$`))
    await expect(page.locator('[data-testid^="listing-listing"]')).toHaveCount(
      2,
    )
  })

  test('uploads an Android screenshot with its AI-generated state', async ({
    page,
  }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath(SHOP, LISTING_IDS.shopAndroid))

    await page.getByRole('button', { name: 'Upload screenshot' }).click()
    const dialog = page.getByRole('dialog')
    const upload = dialog.getByRole('button', { name: 'Upload', exact: true })
    await dialog.locator('#listing-screenshot-file').setInputFiles({
      name: 'home.png',
      mimeType: 'image/png',
      buffer: PNG,
    })
    await expect(dialog).toContainText('home.png')

    await page.locator('#listing-screenshot-set').click()
    await expect(page.getByRole('option', { name: 'App icon' })).toHaveCount(0)
    await page.getByRole('option', { name: 'Feature graphic' }).click()
    await expect(upload).toBeDisabled()
    await choose(page, '#listing-screenshot-ai', 'Generated by AI')
    await screenshot(page, 'distribution-listing-upload.png')
    await upload.click()
    await expect(dialog).toBeHidden()

    const request = mock.requests.find(
      (candidate) =>
        candidate.method === 'POST' && candidate.path.endsWith('/screenshots'),
    )
    expect(request?.body).toMatchObject({
      set: 'featureGraphic',
      aiGeneratedState: 'aiGeneratedStateAiGeneratedDeveloperAttested',
      file: { name: 'home.png', size: PNG.length },
    })
    const screenshotId = String(request?.body.screenshotId)
    const group = page.getByTestId('screenshot-set-featureGraphic')
    await expect(group).toContainText('Feature graphic')
    await expect(group.getByTestId(`screenshot-${screenshotId}`)).toContainText(
      'Generated by AI',
    )
  })

  test('uploads an iOS screenshot to a placement group', async ({ page }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath(SHOP, LISTING_IDS.shopIos))

    await page.getByRole('button', { name: 'Upload screenshot' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.getByText('AI-generated')).toHaveCount(0)
    await dialog.locator('#listing-screenshot-file').setInputFiles({
      name: 'ipad.jpg',
      mimeType: 'image/jpeg',
      buffer: PNG,
    })
    await dialog.getByLabel('Placement group').fill(' ipadPro129 ')
    await dialog.getByRole('button', { name: 'Upload', exact: true }).click()
    await expect(dialog).toBeHidden()

    const request = mock.requests.find(
      (candidate) =>
        candidate.method === 'POST' && candidate.path.endsWith('/screenshots'),
    )
    expect(request?.body.set).toBe('ipadPro129')
    expect(request?.body).not.toHaveProperty('aiGeneratedState')
    await expect(page.getByTestId('screenshot-set-ipadPro129')).toBeVisible()
  })

  test('deletes a screenshot', async ({ page }) => {
    await mockDistributionApi(page)
    const mock = await mockDistributionListings(page)
    await page.goto(listingsPath(SHOP, LISTING_IDS.shopAndroid))

    const row = page.getByTestId(`screenshot-${LISTING_IDS.screenshots.icon}`)
    await row.getByRole('button', { name: /Delete screenshot/ }).click()
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Delete', exact: true })
      .click()

    await expect(row).toHaveCount(0)
    await expect(page.getByTestId('screenshot-set-icon')).toHaveCount(0)
    expect(
      findRequest(
        mock.requests,
        'DELETE',
        `/distribution/apps/${SHOP}/listings/${LISTING_IDS.shopAndroid}/screenshots/${LISTING_IDS.screenshots.icon}`,
      ),
    ).toBeDefined()
  })

  test('keeps a read-only role out of listing changes', async ({ page }) => {
    await mockDistributionApi(page, { role: 'readonly' })
    await mockDistributionListings(page)
    await page.goto(listingsPath())

    await expect(page.locator('[data-testid^="listing-listing"]')).toHaveCount(
      3,
    )
    await expectTooltip(
      page.getByRole('button', { name: 'Create listing' }),
      "You don't have permission to create listings.",
    )

    await page.getByTestId(`listing-${LISTING_IDS.shopAndroid}`).click()
    await expect(page.getByLabel('Name')).toBeDisabled()
    await expectTooltip(
      page.getByTestId('listing-text').getByRole('button', { name: 'Update' }),
      "You don't have permission to update listings.",
    )
    await expect(
      page.getByRole('button', { name: 'Upload screenshot' }),
    ).toBeDisabled()
    await expect(
      page
        .getByTestId(`screenshot-${LISTING_IDS.screenshots.phone}`)
        .getByRole('button', { name: /Delete screenshot/ }),
    ).toBeDisabled()
    await expect(
      page
        .getByTestId('listing-delete')
        .getByRole('button', { name: 'Delete listing' }),
    ).toBeDisabled()
  })
})

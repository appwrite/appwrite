import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * A paid organization whose primary card, issued in India, has no billing
 * address is blocked by a curtain for the card's owner until they add one
 * (mocked API and Stripe.js).
 */

const ORG_ID = 'org-address'

const ACCOUNT = {
  $id: 'user-owner',
  name: 'Asha Owner',
  email: 'asha.owner@example.com',
}

const PRO_PLAN = {
  $id: 'tier-1',
  name: 'Pro',
  order: 1,
  price: 25,
  selfService: true,
}

const CARD = {
  $id: 'card-visa',
  providerMethodId: 'pm_card_visa',
  clientSecret: '',
  brand: 'visa',
  last4: '4242',
  expiryMonth: 12,
  expiryYear: 2030,
  expired: false,
  failed: false,
  userId: ACCOUNT.$id,
  country: 'IN',
}

const ADDRESS = {
  name: 'Asha Owner',
  address: {
    line1: '12 MG Road',
    line2: null,
    city: 'Bengaluru',
    state: 'KA',
    postal_code: '560001',
    country: 'IN',
  },
}

const NOT_FOUND = {
  message: 'Not found',
  code: 404,
  type: 'general_route_not_found',
  version: '1.0',
}

type MockState = {
  organization: Record<string, unknown>
  methods: (typeof CARD)[]
  addressSaves: Record<string, unknown>[]
  taxIds: string[]
}

// Stripe.js cannot load against mocks; `__emitAddress` stands in for typing.
const STRIPE = `
  window.__STRIPE_PUBLISHABLE_KEY__ = 'pk_test_mocked'
  window.__address = ${JSON.stringify(ADDRESS)}
  window.__listeners = []
  window.__emitAddress = (value) => {
    window.__address = value
    for (const listener of window.__listeners) listener({ complete: true, value })
  }
  window.Stripe = function () {
    return {
      elements: () => ({
        create: () => ({
          mount: (container) => { container.textContent = 'Address Element' },
          unmount: () => {},
          on: (event, listener) => { if (event === 'change') window.__listeners.push(listener) },
          getValue: async () => ({ complete: true, value: window.__address }),
        }),
        submit: async () => ({}),
      }),
    }
  }
`

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  return {
    'access-control-allow-origin':
      request.headers()['origin'] ?? 'http://localhost:4173',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      request.headers()['access-control-request-headers'] ??
      'content-type,x-appwrite-project,x-appwrite-response-format',
  }
}

async function mockApis(page: Page, state: MockState) {
  await page.addInitScript(STRIPE)
  // Billing lives in the Cloud profile.
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { userVerification: false } }),
    )
  })
  await page.route('https://js.stripe.com/**', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: STRIPE }),
  )
  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
    const request = route.request()
    const method = request.method()
    const headers = corsHeaders(route)
    if (method === 'OPTIONS') return route.fulfill({ status: 204, headers })

    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    const path = appwriteApiPath(request.url())
    // An older account, so the console skips the new-account onboarding.
    const now = '2024-01-01T00:00:00.000Z'

    if (
      method === 'PATCH' &&
      path === `/account/payment-methods/${CARD.$id}/billing-address`
    ) {
      state.addressSaves.push(request.postDataJSON())
      state.organization.billingAddressId = 'addr-1'
      return json(200, CARD)
    }
    if (method === 'PATCH' && path === `/organizations/${ORG_ID}/taxId`) {
      state.taxIds.push(request.postDataJSON().taxId)
      return json(200, state.organization)
    }
    if (method !== 'GET') return json(404, NOT_FOUND)

    if (path === '/account') {
      return json(200, {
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
      })
    }
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/payment-methods') {
      return json(200, {
        total: state.methods.length,
        paymentMethods: state.methods,
      })
    }
    if (path === '/organizations' || path === '/teams') {
      return json(200, { total: 1, teams: [state.organization] })
    }
    if (path === `/organizations/${ORG_ID}` || path === `/teams/${ORG_ID}`) {
      return json(200, state.organization)
    }
    if (path === `/organizations/${ORG_ID}/roles`) {
      return json(200, {
        roles: ['owner'],
        scopes: [
          'projects.read',
          'billing.read',
          'billing.write',
          'teams.read',
        ],
      })
    }
    if (path === `/organizations/${ORG_ID}/plan`) return json(200, PRO_PLAN)
    const offeredPlan = [PRO_PLAN].find(
      (item) => path === `/console/plans/${item.$id}`,
    )
    if (offeredPlan) return json(200, offeredPlan)
    return json(404, NOT_FOUND)
  })
}

function initialState(methods = [CARD]): MockState {
  return {
    organization: {
      $id: ORG_ID,
      name: 'Asha Labs',
      billingPlan: 'tier-1',
      paymentMethodId: CARD.$id,
      billingAddressId: null,
      status: 'active',
    },
    methods,
    addressSaves: [],
    taxIds: [],
  }
}

const curtain = (page: Page) =>
  page.getByRole('dialog').filter({
    has: page.getByRole('heading', { name: 'Add your billing address' }),
  })

test('the card owner adds the address and the curtain goes away', async ({
  page,
}) => {
  const state = initialState()
  await mockApis(page, state)
  await page.goto(`/organizations/${ORG_ID}`)

  await expect(curtain(page)).toBeVisible({ timeout: 30_000 })
  await page.keyboard.press('Escape')
  await expect(curtain(page)).toBeVisible()

  await curtain(page).getByRole('button', { name: 'Save' }).click()
  await expect(curtain(page)).toBeHidden()
  expect(state.addressSaves).toEqual([
    {
      country: 'IN',
      streetAddress: '12 MG Road',
      addressLine2: null,
      city: 'Bengaluru',
      state: 'KA',
      postalCode: '560001',
    },
  ])
  expect(state.taxIds).toEqual([])
})

test('the business switch shows for an Indian card before any edit', async ({
  page,
}) => {
  await mockApis(page, initialState())
  await page.goto(`/organizations/${ORG_ID}`)
  await expect(curtain(page)).toBeVisible({ timeout: 30_000 })
  await expect(
    page.getByRole('switch', { name: 'Buying for a business' }),
  ).toBeVisible()

  await page.evaluate(
    (value) => {
      ;(
        window as unknown as { __emitAddress: (value: unknown) => void }
      ).__emitAddress(value)
    },
    { ...ADDRESS, address: { ...ADDRESS.address, country: 'US' } },
  )
  await expect(
    page.getByRole('switch', { name: 'Buying for a business' }),
  ).toBeHidden()
})

test('an Indian business needs a valid GSTIN, then saves it', async ({
  page,
}) => {
  const state = initialState()
  await mockApis(page, state)
  await page.goto(`/organizations/${ORG_ID}`)
  await expect(curtain(page)).toBeVisible({ timeout: 30_000 })

  await page.getByRole('switch', { name: 'Buying for a business' }).click()
  await expect(
    page.getByText('Enter a GSTIN to buy for a business.'),
  ).toBeVisible()
  const save = curtain(page).getByRole('button', { name: 'Save' })
  await expect(save).toBeDisabled()

  await page.locator('#tax-id').fill('29abcde1234')
  await expect(
    page.getByText('Enter a valid 15-character GSTIN.'),
  ).toBeVisible()
  await expect(save).toBeDisabled()

  await page.locator('#tax-id').fill('29abcde1234f1z5')
  await save.click()
  await expect(curtain(page)).toBeHidden()
  expect(state.addressSaves).toHaveLength(1)
  expect(state.taxIds).toEqual(['29ABCDE1234F1Z5'])
})

test('a postal code over 10 characters blocks saving', async ({ page }) => {
  await mockApis(page, initialState())
  await page.goto(`/organizations/${ORG_ID}`)
  await expect(curtain(page)).toBeVisible({ timeout: 30_000 })
  await page.evaluate(
    (value) => {
      ;(
        window as unknown as { __emitAddress: (value: unknown) => void }
      ).__emitAddress(value)
    },
    {
      ...ADDRESS,
      address: { ...ADDRESS.address, postal_code: '560001-12345' },
    },
  )

  await expect(
    page.getByText('Postal code can be at most 10 characters.'),
  ).toBeVisible()
  await expect(
    curtain(page).getByRole('button', { name: 'Save' }),
  ).toBeDisabled()
})

test('a member who does not own the card sees no curtain', async ({ page }) => {
  await mockApis(page, initialState([]))
  const methods = page.waitForResponse((response) =>
    response.url().endsWith('/account/payment-methods'),
  )
  await page.goto(`/organizations/${ORG_ID}`)
  await methods
  await expect(page.getByText('Asha Labs').first()).toBeVisible({
    timeout: 30_000,
  })
  await expect(curtain(page)).toHaveCount(0)
})

test('the owner of a card issued outside India sees no curtain', async ({
  page,
}) => {
  await mockApis(page, initialState([{ ...CARD, country: 'US' }]))
  const methods = page.waitForResponse((response) =>
    response.url().endsWith('/account/payment-methods'),
  )
  await page.goto(`/organizations/${ORG_ID}`)
  await methods
  await expect(page.getByText('Asha Labs').first()).toBeVisible({
    timeout: 30_000,
  })
  await expect(curtain(page)).toHaveCount(0)
})

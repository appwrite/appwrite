import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * Changing plan with a card added on the way (mocked API and Stripe.js).
 *
 * Cloud checks an organization's default card against its current plan. An
 * organization on Start may move to Pro with a card Start does not take, so
 * only the plan change may attach the new card.
 */

const ORG_ID = 'org-new-card'
const START_REFUSAL =
  'The Start plan is only available with a payment card issued in India.'
const DECLINED = 'Your card was declined.'

const START = {
  $id: 'tier-1-1',
  name: 'Start',
  order: 5,
  price: 10,
  desc: 'The Start plan',
  selfService: true,
  eligibleCountries: ['IN'],
}
const FREE = {
  $id: 'tier-0',
  name: 'Free',
  order: 0,
  price: 0,
  desc: 'The Free plan',
  selfService: true,
}
const PRO = {
  $id: 'tier-1',
  name: 'Pro',
  order: 10,
  price: 25,
  desc: 'The Pro plan',
  selfService: true,
}
const PLANS = [FREE, START, PRO]

const OLD_CARD = {
  $id: 'card-old',
  providerMethodId: 'pm_old',
  clientSecret: '',
  last4: '1111',
  brand: 'visa',
  expiryMonth: 12,
  expiryYear: 2030,
  name: 'Ola Owner',
}
const NEW_CARD = {
  ...OLD_CARD,
  $id: 'card-new',
  providerMethodId: 'pm_new',
  last4: '4242',
}

type MockState = {
  plan: string
  cards: (typeof OLD_CARD)[]
  /** Payment methods created on the account. */
  created: number
  /** Cards set as the organization's default outside a plan change. */
  defaults: string[]
  planChanges: { billingPlan: string; paymentMethodId: string }[]
  /** Messages the next plan changes fail with. */
  failures: string[]
}

function mockState(overrides: Partial<MockState> = {}): MockState {
  return {
    plan: START.$id,
    cards: [OLD_CARD],
    created: 0,
    defaults: [],
    planChanges: [],
    failures: [],
    ...overrides,
  }
}

function corsHeaders(route: Route): Record<string, string> {
  const headers = route.request().headers()
  return {
    'access-control-allow-origin': headers['origin'] ?? 'http://localhost:4173',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      headers['access-control-request-headers'] ?? 'content-type',
  }
}

async function mockAppwriteApi(page: Page, state: MockState) {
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
    const organization = () => ({
      $id: ORG_ID,
      name: 'New Card Org',
      billingPlan: state.plan,
      billingPlanId: state.plan,
      paymentMethodId: state.cards[0]?.$id ?? '',
    })
    const body = () => JSON.parse(request.postData() ?? '{}')

    if (method === 'POST' && path === '/account/payment-methods') {
      state.created += 1
      return json(201, {
        ...NEW_CARD,
        providerMethodId: '',
        last4: '',
        clientSecret: 'seti_new_secret_x',
      })
    }
    if (path === `/account/payment-methods/${NEW_CARD.$id}/provider`) {
      state.cards = [...state.cards, NEW_CARD]
      return json(200, NEW_CARD)
    }
    if (
      method === 'PATCH' &&
      path === `/organizations/${ORG_ID}/payment-method`
    ) {
      state.defaults.push(body().paymentMethodId)
      return state.plan === START.$id
        ? json(400, {
            code: 400,
            type: 'billing_plan_region_not_eligible',
            message: START_REFUSAL,
          })
        : json(200, organization())
    }
    if (method === 'PATCH' && path === `/organizations/${ORG_ID}/plan`) {
      const { billingPlan, paymentMethodId } = body()
      state.planChanges.push({ billingPlan, paymentMethodId })
      const failure = state.failures.shift()
      if (failure) return json(402, { code: 402, message: failure })
      state.plan = billingPlan
      return json(200, organization())
    }
    if (path === `/organizations/${ORG_ID}/plan/estimations`) {
      const plan = PLANS.find((item) => item.$id === body().billingPlan) ?? PRO
      return json(200, {
        currency: 'USD',
        amount: plan.price,
        grossAmount: plan.price,
        discount: 0,
        credits: 0,
        items: [{ label: `${plan.name} plan`, value: plan.price }],
        discounts: [],
        recurringCharge: plan.price,
        recurringInterval: 'P30D',
      })
    }
    if (path === `/organizations/${ORG_ID}/validate`) {
      // Stripe's return in the wizard: the earlier payment never landed.
      return state.planChanges.length > 0
        ? json(200, organization())
        : json(402, { code: 402, message: DECLINED })
    }
    if (method !== 'GET') return json(404, { code: 404, message: 'Not found' })

    if (path === '/locale') return json(200, { countryCode: 'IN', eu: false })
    if (path === '/account') {
      const now = new Date().toISOString()
      return json(200, {
        $id: 'user-owner',
        name: 'Ola Owner',
        email: 'ola.owner@example.com',
        $createdAt: now,
        $updatedAt: now,
        registration: now,
        status: true,
        labels: [],
        emailVerification: true,
        mfa: false,
        prefs: {},
        targets: [],
      })
    }
    if (path === '/account/prefs') return json(200, {})
    if (path === '/account/payment-methods') {
      return json(200, {
        total: state.cards.length,
        paymentMethods: state.cards,
      })
    }
    if (path === '/organizations') {
      return json(200, { total: 1, teams: [organization()] })
    }
    if (path === `/organizations/${ORG_ID}`) return json(200, organization())
    if (path === `/organizations/${ORG_ID}/plan`) {
      return json(
        200,
        PLANS.find((item) => item.$id === state.plan),
      )
    }
    if (path === `/organizations/${ORG_ID}/roles`) {
      return json(200, {
        roles: ['owner'],
        scopes: ['billing.read', 'billing.write', 'organizations.write'],
      })
    }
    if (path === '/console/plans') {
      return json(200, { total: PLANS.length, plans: PLANS })
    }
    const byId = PLANS.find((item) => path === `/console/plans/${item.$id}`)
    if (byId) return json(200, byId)
    if (path === '/organization/projects') {
      return json(200, { total: 0, projects: [] })
    }
    return json(404, { code: 404, message: 'Not found' })
  })
}

/** Fake Stripe.js whose card form confirms any card. */
async function mockStripe(page: Page) {
  const script = `
    window.__STRIPE_PUBLISHABLE_KEY__ = 'pk_test_mocked'
    window.Stripe = function () {
      let status = 'requires_payment_method'
      const setupIntent = () => ({
        id: 'seti_new',
        status,
        payment_method: status === 'succeeded' ? 'pm_new' : null,
      })
      return {
        retrieveSetupIntent: async () => ({ setupIntent: setupIntent() }),
        confirmSetup: async () => {
          status = 'succeeded'
          return { setupIntent: setupIntent() }
        },
        elements: () => ({
          create: (type) => ({
            mount: (container) => container.setAttribute('data-mocked', type),
            unmount: () => {},
            on: () => {},
          }),
          submit: async () => ({}),
        }),
      }
    }
  `
  await page.addInitScript(script)
  await page.route('https://js.stripe.com/**', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: script }),
  )
}

async function openCheckoutWithNewCard(page: Page, plan: string) {
  await page.goto(`/upgrade?orgId=${ORG_ID}&plan=${plan}&step=checkout`)
  await page.getByRole('tab', { name: 'New card' }).click()
  await expect(page.locator('[data-mocked="payment"]')).toBeAttached()
}

const payButton = (page: Page, plan: string) =>
  page.getByRole('button', { name: `Upgrade to ${plan} · Pay` })

test.describe('plan change with a new card (mocked API)', () => {
  test('Start upgrades to Pro with a card Start does not take', async ({
    page,
  }) => {
    const state = mockState()
    await mockAppwriteApi(page, state)
    await mockStripe(page)

    await openCheckoutWithNewCard(page, PRO.$id)
    await payButton(page, 'Pro').click()

    await expect(page.getByText('New Card Org is on Pro')).toBeVisible()
    expect(state.defaults).toEqual([])
    expect(state.planChanges).toEqual([
      { billingPlan: PRO.$id, paymentMethodId: NEW_CARD.$id },
    ])
  })

  test('a retry after a failed plan change charges the same new card', async ({
    page,
  }) => {
    const state = mockState({ failures: [DECLINED] })
    await mockAppwriteApi(page, state)
    await mockStripe(page)

    await openCheckoutWithNewCard(page, PRO.$id)
    await payButton(page, 'Pro').click()

    await expect(page.getByText(DECLINED)).toBeVisible()
    await expect(page.getByRole('radio', { name: /4242/ })).toBeChecked()
    expect(state.defaults).toEqual([])

    await payButton(page, 'Pro').click()
    await expect(page.getByText('New Card Org is on Pro')).toBeVisible()
    expect(state.created).toBe(1)
    expect(state.planChanges.map((change) => change.paymentMethodId)).toEqual([
      NEW_CARD.$id,
      NEW_CARD.$id,
    ])
  })

  test("Start still refuses a card it does not take, in Cloud's words", async ({
    page,
  }) => {
    const state = mockState({ plan: FREE.$id, failures: [START_REFUSAL] })
    await mockAppwriteApi(page, state)
    await mockStripe(page)

    await openCheckoutWithNewCard(page, START.$id)
    await payButton(page, 'Start').click()

    await expect(page.getByText(START_REFUSAL)).toBeVisible()
    expect(state.defaults).toEqual([])
    expect(state.plan).toBe(FREE.$id)
  })

  test('the wizard selects a new card and leaves it to the plan change', async ({
    page,
  }) => {
    const state = mockState()
    await mockAppwriteApi(page, state)
    await mockStripe(page)

    // Stripe's return after authentication is the wizard's way to an upgrade.
    await page.goto(
      `/upgrade?orgId=${ORG_ID}&plan=${PRO.$id}&type=payment_confirmed`,
    )
    await page.getByRole('button', { name: 'Add payment method' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.locator('[data-mocked="payment"]')).toBeAttached()
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(page.locator('#payment-method')).toContainText('4242')
    await page.getByRole('button', { name: 'Change plan' }).click()

    await expect
      .poll(() => state.planChanges)
      .toEqual([{ billingPlan: PRO.$id, paymentMethodId: NEW_CARD.$id }])
    expect(state.defaults).toEqual([])
  })

  test('a card added in billing settings still becomes the default', async ({
    page,
  }) => {
    const state = mockState({ plan: PRO.$id, cards: [] })
    await mockAppwriteApi(page, state)
    await mockStripe(page)

    await page.goto(`/organizations/${ORG_ID}/settings/billing`)
    await page
      .getByRole('button', { name: 'Add payment method' })
      .first()
      .click()
    const dialog = page.getByRole('dialog')
    await expect(dialog.locator('[data-mocked="payment"]')).toBeAttached()
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()

    await expect.poll(() => state.defaults).toEqual([NEW_CARD.$id])
  })
})

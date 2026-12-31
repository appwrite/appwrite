import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * `/compliance`: every organization of the account on one page, so a link can
 * be sent to a customer without knowing their organization. Each organization
 * shows its BAA and single sign-on add-ons and enables them (the price shows in
 * the dialog, not on the page), and its SOC 2 add-on, sold by sales, goes to
 * the sales form for that organization. `?orgId=` lists one organization first.
 *
 * The API is mocked at the network layer so the real page runs.
 */

const NOW = '2026-12-16T09:30:00.000+00:00'

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Dana Levi',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'dana@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ADDONS = {
  baa: false,
  premiumGeoDB: false,
  premiumGeoDBOrg: false,
  sso: false,
  ssoOrg: false,
}
const FREE = {
  $id: 'tier-0',
  name: 'Free',
  order: 0,
  price: 0,
  supportedAddons: ADDONS,
}
const PRO = {
  $id: 'tier-1',
  name: 'Pro',
  order: 1,
  price: 25,
  supportedAddons: { ...ADDONS, baa: true, ssoOrg: true },
}

function organization(id: string, name: string, plan: string) {
  return {
    $id: id,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    total: 1,
    billingPlan: plan,
    billingPlanId: plan,
    billingEmail: ACCOUNT.email,
    paymentMethodId: 'pm-doc-1',
    status: 'active',
  } satisfies Partial<Models.Organization<Models.Preferences>>
}

/** Pro, no BAA yet, the account owns it */
const CLINIC = organization('org-clinic', 'Northwind Clinic', PRO.$id)
/** Pro, BAA and single sign-on active */
const HEALTH = organization('org-health', 'Acme Health', PRO.$id)
/** Free: the BAA needs an upgrade */
const HOBBY = organization('org-hobby', 'Weekend Project', FREE.$id)
/** Pro, but the account is a developer there */
const PARTNER = organization('org-partner', 'Partner Labs', PRO.$id)
const ORGANIZATIONS = [CLINIC, HEALTH, HOBBY, PARTNER]

const BAA_PRICE = {
  addonKey: 'baa',
  name: 'HIPAA BAA',
  monthlyPrice: 350,
  proratedAmount: 175,
  remainingDays: 15,
  totalCycleDays: 30,
  currency: 'USD',
  billingCycleEnd: '2026-12-31T00:00:00.000+00:00',
}

const SSO_PRICE = {
  ...BAA_PRICE,
  addonKey: 'ssoOrg',
  name: 'Single sign-on',
  monthlyPrice: 150,
  proratedAmount: 75,
}

function addon(key: 'baa' | 'ssoOrg', organizationId: string) {
  return {
    $id: `addon-${key}-${organizationId}`,
    $createdAt: NOW,
    $updatedAt: NOW,
    $permissions: [],
    key,
    resourceType: 'organization',
    resourceId: organizationId,
    status: 'active',
    currentValue: 1,
    nextValue: null,
  }
}

interface Mock {
  /** Active add-ons, as `<key>:<organizationId>` */
  active: Set<string>
  /** Add-ons enabled through the API, as `<key>:<organizationId>` */
  enabled: string[]
}

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

async function mockAppwriteApi(page: Page): Promise<Mock> {
  const mock: Mock = {
    active: new Set([`baa:${HEALTH.$id}`, `ssoOrg:${HEALTH.$id}`]),
    enabled: [],
  }
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    if (!apiPath || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    const method = request.method()

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return method === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, {})
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (apiPath === '/console/variables') return json(200, {})
    const offeredPlan = [FREE, PRO].find(
      (item) => apiPath === `/console/plans/${item.$id}`,
    )
    if (offeredPlan) return json(200, offeredPlan)
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, {
        total: ORGANIZATIONS.length,
        teams: ORGANIZATIONS,
      })

    const scoped = apiPath.match(/^\/(?:organizations|teams)\/([^/]+)(\/.*)?$/)
    const org = ORGANIZATIONS.find((item) => item.$id === scoped?.[1])
    if (scoped && org) {
      const rest = scoped[2] ?? ''
      if (rest === '') return json(200, org)
      if (rest === '/plan')
        return json(200, org.billingPlan === PRO.$id ? PRO : FREE)
      if (rest === '/roles')
        return json(200, {
          roles: [org === PARTNER ? 'developer' : 'owner'],
          scopes: ['projects.read', 'projects.write'],
        })
      if (rest === '/addons' && method === 'GET') {
        const addons = (['baa', 'ssoOrg'] as const)
          .filter((key) => mock.active.has(`${key}:${org.$id}`))
          .map((key) => addon(key, org.$id))
        return json(200, { total: addons.length, addons })
      }
      if (rest === '/addons/baa/price') return json(200, BAA_PRICE)
      if (rest === '/addons/ssoOrg/price') return json(200, SSO_PRICE)
      // `sso` is the path of the organization's `ssoOrg` add-on
      const created = { '/addons/baa': 'baa', '/addons/sso': 'ssoOrg' }[rest]
      if (created && method === 'POST') {
        const key = created as 'baa' | 'ssoOrg'
        mock.enabled.push(`${key}:${org.$id}`)
        mock.active.add(`${key}:${org.$id}`)
        return json(201, addon(key, org.$id))
      }
      if (rest.endsWith('/memberships'))
        return json(200, { total: 0, memberships: [] })
      if (rest.endsWith('/aggregations'))
        return json(200, { total: 0, aggregations: [] })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return mock
}

function card(page: Page, name: string) {
  return page
    .getByRole('list', { name: 'Organizations' })
    .getByRole('listitem')
    .filter({ hasText: name })
}

function panel(page: Page, name: string, addon: string) {
  return card(page, name).getByRole('region', { name: addon })
}

test.describe('Compliance', () => {
  test('lists every organization with its add-ons', async ({ page }) => {
    await mockAppwriteApi(page)
    await page.goto('/compliance')

    await expect(
      page.getByRole('heading', { level: 1, name: 'Compliance' }),
    ).toBeVisible()

    // Test for SUCCESS
    const clinicBaa = panel(page, CLINIC.name, 'HIPAA BAA')
    await expect(
      clinicBaa.getByRole('button', { name: 'Enable BAA' }),
    ).toBeEnabled()
    await expect(clinicBaa).toContainText('Paid add-on')
    // Prices wait for the enable dialog
    await expect(card(page, CLINIC.name)).not.toContainText('$')
    await expect(
      panel(page, CLINIC.name, 'Single sign-on').getByRole('button', {
        name: 'Enable SSO',
      }),
    ).toBeEnabled()

    await expect(panel(page, HEALTH.name, 'HIPAA BAA')).toContainText(
      '$350.00/month',
    )
    await expect(
      panel(page, HEALTH.name, 'HIPAA BAA').getByRole('link', {
        name: 'Manage',
      }),
    ).toHaveAttribute('href', `/organizations/${HEALTH.$id}/settings/compliance`)
    await expect(panel(page, HEALTH.name, 'Single sign-on')).toContainText(
      '$150.00/month',
    )
    await expect(
      panel(page, HEALTH.name, 'Single sign-on').getByRole('link', {
        name: 'Manage',
      }),
    ).toHaveAttribute('href', `/organizations/${HEALTH.$id}/settings/sso`)

    for (const addon of ['HIPAA BAA', 'Single sign-on']) {
      await expect(
        panel(page, HOBBY.name, addon).getByRole('button', {
          name: 'Upgrade plan',
        }),
      ).toBeEnabled()
    }

    const soc2 = panel(page, CLINIC.name, 'SOC 2 Type II')
    await expect(soc2).toContainText('Paid add-on')
    const request = soc2.getByRole('link', { name: 'Request add-on' })
    await expect(request).toHaveAttribute('href', /orgId=org-clinic/)
    await expect(request).toHaveAttribute('href', /source=compliance/)

    // Test for FAILURE: only owners enable add-ons
    await expect(
      panel(page, PARTNER.name, 'HIPAA BAA').getByRole('button', {
        name: 'Enable BAA',
      }),
    ).toBeDisabled()
    await expect(
      panel(page, PARTNER.name, 'Single sign-on').getByRole('button', {
        name: 'Enable SSO',
      }),
    ).toBeDisabled()

    await expect(
      page.getByRole('button', { name: /Download DPA/ }),
    ).toBeVisible()
    await expect(
      page.getByRole('link', { name: 'Contact sales' }),
    ).toBeVisible()
  })

  test('lists the linked organization first', async ({ page }) => {
    await mockAppwriteApi(page)
    await page.goto(`/compliance?orgId=${PARTNER.$id}`)

    const cards = page
      .getByRole('list', { name: 'Organizations' })
      .getByRole('listitem')
    await expect(cards).toHaveCount(ORGANIZATIONS.length)
    await expect(cards.first()).toContainText(PARTNER.name)
    await expect(
      page.getByRole('link', { name: 'Contact sales' }),
    ).toHaveAttribute('href', new RegExp(`orgId=${PARTNER.$id}`))
  })

  test('enables the BAA for one organization', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await page.goto('/compliance')

    const baa = panel(page, CLINIC.name, 'HIPAA BAA')
    await baa.getByRole('button', { name: 'Enable BAA' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toContainText('$350.00')
    await expect(dialog).toContainText('$175.00')
    await dialog.getByRole('button', { name: 'Accept & Enable' }).click()

    await expect(dialog).toBeHidden()
    await expect(baa).toContainText('Active')
    await expect(baa).toContainText('$350.00/month')
    expect(mock.enabled).toEqual([`baa:${CLINIC.$id}`])
  })

  test('enables single sign-on for one organization', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await page.goto('/compliance')

    const sso = panel(page, CLINIC.name, 'Single sign-on')
    await sso.getByRole('button', { name: 'Enable SSO' }).click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toContainText('$150.00')
    await dialog.getByRole('button', { name: 'Enable', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(sso).toContainText('Active')
    await expect(sso).toContainText('$150.00/month')
    expect(mock.enabled).toEqual([`ssoOrg:${CLINIC.$id}`])
  })
})

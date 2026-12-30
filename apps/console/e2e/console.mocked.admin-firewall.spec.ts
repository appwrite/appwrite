import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'

/**
 * `/admin/firewall`: the Console's own WAF rules on `/v1/admin/waf/rules`.
 * The Admin API answers only to staff accounts, so the Appwrite API is mocked
 * at the network layer.
 */

const now = new Date().toISOString()

const OPERATOR = {
  $id: 'operator000000000001',
  $createdAt: now,
  $updatedAt: now,
  name: 'Ops Operator',
  email: 'operator@appwrite.io',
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
  impersonator: true,
}

type MockRule = Record<string, unknown> & { $id: string }

function rule(overrides: MockRule): MockRule {
  return {
    $createdAt: now,
    $updatedAt: now,
    projectId: 'console',
    resourceType: 'api',
    resourceId: '',
    description: '',
    enabled: true,
    priority: 100,
    conditions: [],
    config: {},
    schedule: null,
    ...overrides,
  }
}

/** Three AS numbers in one condition: more than the builder holds. */
const PROXIES = rule({
  $id: 'deny-proxy-asns',
  name: 'Deny proxy networks',
  action: 'deny',
  priority: 10,
  conditions: [
    JSON.stringify({
      method: 'equal',
      attribute: 'autonomousSystemNumber',
      values: ['13335', '16509', '14061'],
    }),
  ],
})

const SIGN_INS = rule({
  $id: 'limit-sign-ins',
  name: 'Limit sign-ins',
  action: 'rateLimit',
  priority: 50,
  conditions: [
    JSON.stringify({
      method: 'startsWith',
      attribute: 'path',
      values: ['/v1/account/sessions'],
    }),
  ],
  config: { limit: 10, interval: 60, key: 'ip', strategy: 'fixedWindow' },
})

type Call = {
  method: string
  path: string
  query: string
  body: Record<string, unknown>
  project: string
  impersonate: string
}

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  return {
    'access-control-allow-origin': request.headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      request.headers()['access-control-request-headers'] ?? '*',
  }
}

async function mockAppwriteApi(page: Page, calls: Call[]) {
  const rules = [PROXIES, SIGN_INS]
  const apiHost = new URL(env.VITE_APPWRITE_ENDPOINT).hostname
  await page.route(
    (url) => url.hostname === apiHost || url.hostname.endsWith(`.${apiHost}`),
    async (route) => {
      const request = route.request()
      const headers = corsHeaders(route)
      if (request.method() === 'OPTIONS') {
        await route.fulfill({ status: 204, headers })
        return
      }
      const json = (status: number, body: unknown) =>
        route.fulfill({
          status,
          headers: { ...headers, 'content-type': 'application/json' },
          body: JSON.stringify(body),
        })

      const url = new URL(request.url())
      const path = url.pathname.replace(/^\/v1/, '')
      const method = request.method()
      const body = JSON.parse(request.postData() || '{}') as Record<
        string,
        unknown
      >
      calls.push({
        method,
        path,
        query: decodeURIComponent(url.search),
        body,
        project: request.headers()['x-appwrite-project'] ?? '',
        impersonate: request.headers()['x-appwrite-impersonate-user-id'] ?? '',
      })

      if (path === '/account') return json(200, OPERATOR)
      if (path === '/account/prefs') {
        return json(200, method === 'GET' ? {} : OPERATOR)
      }
      if (path === '/admin/waf/rules' && method === 'GET') {
        return json(200, { total: rules.length, rules })
      }
      if (path.startsWith('/admin/waf/rules/') && method === 'POST') {
        const created = rule({
          $id: String(body.ruleId),
          name: body.name,
          action: path.split('/').pop(),
          priority: body.priority,
          conditions: body.conditions,
        })
        rules.push(created)
        return json(201, created)
      }
      if (path.startsWith('/admin/waf/rules/') && method === 'PATCH') {
        const id = path.split('/').pop()
        const index = rules.findIndex((r) => r.$id === id)
        rules[index] = { ...rules[index]!, ...body }
        return json(200, rules[index])
      }
      if (path.startsWith('/admin/waf/rules/') && method === 'DELETE') {
        const id = path.split('/').pop()
        rules.splice(
          rules.findIndex((r) => r.$id === id),
          1,
        )
        await route.fulfill({ status: 204, headers })
        return
      }
      if (method === 'GET') return json(200, { total: 0 })
      return json(404, {
        message: 'Not found',
        code: 404,
        type: 'general_route_not_found',
        version: '1.0',
      })
    },
  )
}

const equal = (attribute: string, ...values: string[]) => ({
  method: 'equal',
  attribute,
  values,
})

/** Email sign-ups from one address. */
const SIGN_UPS_FROM_IP = [
  equal('ip', '203.0.113.7'),
  equal('method', 'POST'),
  equal('path', '/v1/account'),
]

/** A link as an abuse report writes it: a plain query string. */
function ruleLink(fields: Record<string, unknown>): string {
  const query = Object.entries({ action: 'rule', ...fields })
    .map(([key, value]) => {
      const text = typeof value === 'string' ? value : JSON.stringify(value)
      return `${key}=${encodeURIComponent(text)}`
    })
    .join('&')
  return `/admin/firewall?${query}`
}

const ruleCalls = (calls: Call[], method: string) =>
  calls.filter(
    (c) => c.method === method && c.path.startsWith('/admin/waf/rules'),
  )

test.describe('admin firewall (mocked API)', () => {
  test('lists the Console rules from the Admin API in priority order', async ({
    page,
  }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/firewall', { waitUntil: 'domcontentloaded' })

    const rows = page.getByRole('row')
    await expect(rows.nth(1)).toContainText('Deny proxy networks')
    await expect(rows.nth(1)).toContainText('13335, 16509, 14061')
    await expect(rows.nth(2)).toContainText('Limit sign-ins')

    const list = ruleCalls(calls, 'GET')[0]
    expect(list?.project).toBe('console')
    expect(list?.impersonate).toBe('')
    expect(list?.query).toContain('"method":"orderAsc","attribute":"priority"')
  })

  test('switches a rule off', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto('/admin/firewall', { waitUntil: 'domcontentloaded' })

    await page
      .getByRole('switch', { name: 'Disable Deny proxy networks' })
      .click()

    await expect
      .poll(() => ruleCalls(calls, 'PATCH').at(-1))
      .toMatchObject({
        path: '/admin/waf/rules/deny/deny-proxy-asns',
        body: { enabled: false },
      })
    await expect(
      page.getByRole('switch', { name: 'Enable Deny proxy networks' }),
    ).not.toBeChecked()
  })

  test('creates a rate limit rule from the builder', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto('/admin/firewall', { waitUntil: 'domcontentloaded' })

    await page.getByRole('button', { name: 'Create rule' }).click()
    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await drawer.getByLabel('Name').fill('Limit health checks')
    await drawer.getByPlaceholder('e.g. /v1/account').fill('/v1/health')
    await drawer.getByRole('combobox').filter({ hasText: 'Deny' }).click()
    await page.getByRole('option', { name: 'Rate limit' }).click()
    await drawer.getByLabel('Request limit').fill('20')
    await drawer.getByRole('button', { name: 'Create rule' }).click()

    await expect(drawer).toBeHidden()
    const create = ruleCalls(calls, 'POST').at(-1)
    expect(create?.path).toBe('/admin/waf/rules/rate-limit')
    expect(create?.body).toMatchObject({
      name: 'Limit health checks',
      resourceType: 'api',
      limit: 20,
      conditions: [
        JSON.stringify({
          method: 'equal',
          attribute: 'path',
          values: ['/v1/health'],
        }),
      ],
    })
    await expect(page.getByRole('row').nth(3)).toContainText(
      'Limit health checks',
    )
  })

  test('renaming a rule the builder cannot hold keeps its conditions', async ({
    page,
  }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto('/admin/firewall', { waitUntil: 'domcontentloaded' })

    await page.getByRole('cell', { name: /^Deny proxy networks/ }).click()
    const drawer = page.getByRole('dialog', { name: 'Update Console rule' })
    await expect(drawer).toContainText('Saving keeps them as they are.')
    await drawer.getByLabel('Name').fill('Deny proxy and VPN networks')
    await drawer.getByRole('button', { name: 'Update' }).click()

    await expect(drawer).toBeHidden()
    const update = ruleCalls(calls, 'PATCH').at(-1)
    expect(update?.path).toBe('/admin/waf/rules/deny/deny-proxy-asns')
    expect(update?.body).toMatchObject({ name: 'Deny proxy and VPN networks' })
    expect(update?.body).not.toHaveProperty('conditions')
  })

  test('deletes a rule after confirming', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto('/admin/firewall', { waitUntil: 'domcontentloaded' })

    await page.getByRole('button', { name: 'rule actions' }).nth(1).click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await page.getByRole('button', { name: 'Delete rule' }).click()

    await expect
      .poll(() => ruleCalls(calls, 'DELETE').at(-1)?.path)
      .toBe('/admin/waf/rules/limit-sign-ins')
    await expect(
      page.getByRole('cell', { name: /^Limit sign-ins/ }),
    ).toBeHidden()
  })

  test('a link fills in the rule and creates nothing until confirmed', async ({
    page,
  }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto(
      ruleLink({
        rule: 'deny',
        name: 'Block scripted sign-ups',
        description: '40 accounts in an hour. Remove after 2027-01-24.',
        priority: '20',
        conditions: SIGN_UPS_FROM_IP,
      }),
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await expect(drawer.getByLabel('Name')).toHaveValue(
      'Block scripted sign-ups',
    )
    await expect(drawer.getByText('Who this rule stops')).toBeVisible()
    expect(ruleCalls(calls, 'POST')).toHaveLength(0)

    await drawer.getByRole('button', { name: 'Create rule' }).click()
    await expect(drawer).toBeHidden()
    await expect(page).toHaveURL(/\/admin\/firewall$/)
    const create = ruleCalls(calls, 'POST').at(-1)
    expect(create?.path).toBe('/admin/waf/rules/deny')
    expect(create?.body).toMatchObject({
      name: 'Block scripted sign-ups',
      description: '40 accounts in an hour. Remove after 2027-01-24.',
      priority: 20,
      conditions: SIGN_UPS_FROM_IP.map((c) => JSON.stringify(c)),
    })
  })

  test('a rule that matches real customers takes a tick, once per change', async ({
    page,
  }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    await page.goto(
      ruleLink({
        rule: 'deny',
        name: 'Block sign-ups',
        conditions: [equal('path', '/v1/account')],
      }),
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    const create = drawer.getByRole('button', { name: 'Create rule' })
    const tick = drawer.getByRole('checkbox', {
      name: 'I checked that no real customers match',
    })
    await expect(
      drawer.getByText('This rule can stop real customers'),
    ).toBeVisible()
    await expect(create).toBeDisabled()
    await tick.click()
    await expect(create).toBeEnabled()

    // The tick was for the rule as it stood.
    await drawer.getByPlaceholder('e.g. /v1/account').fill('/v1/teams')
    await expect(tick).not.toBeChecked()
    await expect(create).toBeDisabled()
    expect(ruleCalls(calls, 'POST')).toHaveLength(0)
  })

  test('a link cannot fill in a bypass', async ({ page }) => {
    await mockAppwriteApi(page, [])
    await page.goto(
      ruleLink({
        rule: 'bypass',
        name: 'Let us in',
        conditions: [equal('ip', '203.0.113.7')],
      }),
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await expect(drawer.getByLabel('Name')).toHaveValue('Let us in')
    await expect(
      drawer.getByRole('combobox').filter({ hasText: 'Deny' }),
    ).toBeVisible()
  })

  test('several addresses in one condition are sent as the link has them', async ({
    page,
  }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    const conditions = [
      equal('ip', '203.0.113.7', '198.51.100.4'),
      ...SIGN_UPS_FROM_IP.slice(1),
    ]
    await page.goto(
      ruleLink({ rule: 'deny', name: 'Block two addresses', conditions }),
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await expect(drawer).toContainText('203.0.113.7, 198.51.100.4')
    await drawer.getByRole('button', { name: 'Create rule' }).click()

    await expect(drawer).toBeHidden()
    expect(ruleCalls(calls, 'POST').at(-1)?.body.conditions).toEqual(
      conditions.map((c) => JSON.stringify(c)),
    )
  })

  test('Copy link opens the same rule for another operator', async ({
    page,
    context,
  }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await mockAppwriteApi(page, [])
    await page.goto(
      ruleLink({
        rule: 'rateLimit',
        name: 'Slow sign-ins',
        conditions: [
          equal('ip', '203.0.113.7'),
          equal('path', '/v1/account/sessions/email'),
        ],
        config: { limit: 7, interval: 90 },
      }),
      { waitUntil: 'domcontentloaded' },
    )

    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await expect(drawer.getByLabel('Request limit')).toHaveValue('7')
    await drawer.getByLabel('Name').fill('Slow password guessing')
    await drawer.getByRole('button', { name: 'Copy link' }).click()
    const link = await page.evaluate(() => navigator.clipboard.readText())

    await page.goto(link, { waitUntil: 'domcontentloaded' })
    await expect(drawer.getByLabel('Name')).toHaveValue(
      'Slow password guessing',
    )
    await expect(drawer.getByLabel('Request limit')).toHaveValue('7')
    await expect(drawer.getByPlaceholder('e.g. /v1/account')).toHaveValue(
      '/v1/account/sessions/email',
    )
  })
})

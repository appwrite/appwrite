import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'
import { appwriteApiPath } from './helpers/appwrite-url'

/**
 * `/waf-rules`: operator page for the firewall rules that apply to the console
 * itself. The Manager endpoints only answer operator accounts, which no public
 * API can create, so the Appwrite API is mocked at the network layer and the
 * test asserts what the page sends.
 */

const OPERATOR = {
  $id: 'operator0000000000001',
  name: 'Ops Operator',
  email: 'operator@appwrite.io',
  impersonator: true,
}

const RULES_PATH = '/manager/console-waf-rules'

type Rule = {
  $id: string
  name: string
  description: string
  action: string
  priority: number
  enabled: boolean
  conditions: Record<string, unknown>[]
  config: Record<string, unknown>
}

function storedRule(rule: Partial<Rule> & Pick<Rule, '$id' | 'name'>) {
  const now = new Date().toISOString()
  return {
    $createdAt: now,
    $updatedAt: now,
    teamId: '',
    projectId: 'console',
    resourceType: 'api',
    resourceId: '',
    description: '',
    action: 'deny',
    priority: 100,
    enabled: true,
    conditions: [],
    config: {},
    ...rule,
  }
}

/** Shaped like the reviewed console catalog: one condition holds several values. */
const PROXY_ASN_RULE = storedRule({
  $id: 'console-block-proxy-asn-signup',
  name: 'Block sign-ups from bot proxy ASNs',
  priority: 3,
  conditions: [
    {
      method: 'and',
      values: [
        { method: 'equal', attribute: 'method', values: ['POST'] },
        { method: 'equal', attribute: 'path', values: ['/v1/account'] },
        {
          method: 'equal',
          attribute: 'autonomousSystemNumber',
          values: ['20598', '48955', '30900'],
        },
      ],
    },
  ],
})

const ISP_RULE = storedRule({
  $id: 'console-block-sneaker-server-isp',
  name: 'Block Sneaker Server ISP',
  priority: 1,
  conditions: [
    { method: 'contains', attribute: 'isp', values: ['Sneaker Server'] },
  ],
})

type Sent = { method: string; path: string; body: unknown }

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  const origin = request.headers()['origin'] ?? 'http://localhost:4173'
  const requested = request.headers()['access-control-request-headers']
  return {
    'access-control-allow-origin': origin,
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      requested ?? 'content-type,x-appwrite-project,x-appwrite-response-format',
    'access-control-expose-headers': 'x-appwrite-session',
  }
}

async function mockAppwriteApi(
  page: Page,
  scenario: { impersonator: boolean; rules: ReturnType<typeof storedRule>[] },
) {
  const rules = [...scenario.rules]
  const sent: Sent[] = []
  const now = new Date().toISOString()

  await page.route(`${env.VITE_APPWRITE_ENDPOINT}/**`, async (route) => {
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

    const path = appwriteApiPath(request.url())
    const method = request.method()

    if (method === 'GET' && path === '/account') {
      return json(200, {
        ...OPERATOR,
        impersonator: scenario.impersonator,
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
    if (method === 'GET' && path === '/account/prefs') return json(200, {})
    if (method === 'GET' && path === '/account/sessions') {
      return json(200, { total: 0, sessions: [] })
    }

    if (path === RULES_PATH || path.startsWith(`${RULES_PATH}/`)) {
      const body = request.postData() ? request.postDataJSON() : undefined
      sent.push({ method, path, body })
      const ruleId = decodeURIComponent(path.slice(RULES_PATH.length + 1))
      const index = rules.findIndex((rule) => rule.$id === ruleId)

      if (method === 'GET') {
        const ordered = [...rules].sort((a, b) => a.priority - b.priority)
        return json(200, { total: ordered.length, rules: ordered })
      }
      if (method === 'POST') {
        const {
          ruleId: id,
          conditions,
          ...rest
        } = body as Record<string, unknown> & {
          ruleId: string
          conditions: string[]
        }
        const created = storedRule({
          ...(rest as Partial<Rule>),
          $id: id,
          name: String(rest.name),
          conditions: conditions.map((c) => JSON.parse(c)),
        })
        rules.push(created)
        return json(201, created)
      }
      if (method === 'PATCH' && index >= 0) {
        rules[index] = { ...rules[index], ...(body as Partial<Rule>) }
        return json(200, rules[index])
      }
      if (method === 'DELETE' && index >= 0) {
        rules.splice(index, 1)
        return route.fulfill({ status: 204, headers })
      }
      return json(404, { message: 'Rule not found', code: 404 })
    }

    return json(404, { message: 'Not found', code: 404 })
  })

  return sent
}

test.describe('console WAF rules (mocked API)', () => {
  test('non-operator is sent to /account and never lists the rules', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: false,
      rules: [ISP_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })

    await expect(page).toHaveURL(/\/account(?:\/|$|\?)/, { timeout: 30_000 })
    expect(sent).toEqual([])
  })

  test('operator sees the rules in priority order and can switch one off', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: true,
      rules: [PROXY_ASN_RULE, ISP_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })

    const rows = page.locator('tbody tr')
    await expect(rows).toHaveCount(2, { timeout: 30_000 })
    // The page renders in the console shell, not under the marketing site header.
    await expect(
      page.getByRole('link', { name: 'Pricing', exact: true }),
    ).toHaveCount(0)
    await expect(rows.nth(0)).toContainText(ISP_RULE.name)
    await expect(rows.nth(0)).toContainText(ISP_RULE.$id)
    await expect(rows.nth(1)).toContainText(PROXY_ASN_RULE.name)
    await expect(rows.nth(1)).toContainText('20598, 48955, 30900')

    const toggle = page.getByRole('switch', {
      name: `Enabled: ${ISP_RULE.name}`,
    })
    await expect(toggle).toBeChecked()
    await toggle.click()

    await expect(toggle).not.toBeChecked()
    await expect
      .poll(() => sent.filter((r) => r.method === 'PATCH'))
      .toEqual([
        {
          method: 'PATCH',
          path: `${RULES_PATH}/${ISP_RULE.$id}`,
          body: { enabled: false },
        },
      ])
  })

  test('operator creates a rule from the conditions builder', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: true,
      rules: [ISP_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })
    await page.getByRole('button', { name: 'Create rule' }).click()

    const drawer = page.getByRole('dialog')
    await drawer.getByLabel('Rule name').fill('Block admin path')
    await drawer.getByPlaceholder('e.g. /v1/account').fill('/v1/admin')
    await drawer.getByRole('button', { name: 'Create', exact: true }).click()

    await expect(page.locator('tbody tr')).toHaveCount(2, { timeout: 30_000 })
    const created = sent.find((r) => r.method === 'POST')
    expect(created?.path).toBe(RULES_PATH)
    expect(created?.body).toMatchObject({
      name: 'Block admin path',
      action: 'deny',
      priority: 100,
      enabled: true,
      conditions: [
        '{"method":"equal","attribute":"path","values":["/v1/admin"]}',
      ],
    })
    expect((created?.body as { ruleId: string }).ruleId).toBeTruthy()
  })

  test('renaming a rule with several values per condition keeps its conditions', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: true,
      rules: [PROXY_ASN_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })
    await page
      .getByRole('button', { name: `Actions for ${PROXY_ASN_RULE.name}` })
      .click()
    await page.getByRole('menuitem', { name: 'Update' }).click()

    const drawer = page.getByRole('dialog')
    // Every ASN shows in the builder, one input per value.
    const asnInputs = drawer.getByPlaceholder('e.g. 15169')
    await expect(asnInputs).toHaveCount(3)
    for (const [index, asn] of ['20598', '48955', '30900'].entries()) {
      await expect(asnInputs.nth(index)).toHaveValue(asn)
    }
    await expect(drawer.getByText('Saving keeps them unchanged.')).toHaveCount(
      0,
    )
    await drawer.getByLabel('Rule name').fill('Block proxy ASNs')
    await drawer.getByRole('button', { name: 'Update', exact: true }).click()

    await expect(page.locator('tbody tr').first()).toContainText(
      'Block proxy ASNs',
      { timeout: 30_000 },
    )
    expect(sent.filter((r) => r.method === 'PATCH')).toEqual([
      {
        method: 'PATCH',
        path: `${RULES_PATH}/${PROXY_ASN_RULE.$id}`,
        body: { name: 'Block proxy ASNs' },
      },
    ])
  })

  test('operator adds a value to a condition with several values', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: true,
      rules: [PROXY_ASN_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })
    await page
      .getByRole('button', { name: `Actions for ${PROXY_ASN_RULE.name}` })
      .click()
    await page.getByRole('menuitem', { name: 'Update' }).click()

    const drawer = page.getByRole('dialog')
    await expect(drawer.getByPlaceholder('e.g. 15169')).toHaveCount(3)
    // The ASN condition is the last one; its Add value adds an empty ASN input.
    await drawer.getByRole('button', { name: 'Add value' }).last().click()
    await drawer.getByPlaceholder('e.g. 15169').last().fill('12345')
    await drawer.getByRole('button', { name: 'Update', exact: true }).click()

    await expect
      .poll(() => sent.filter((r) => r.method === 'PATCH').length)
      .toBe(1)
    const patch = sent.find((r) => r.method === 'PATCH')
    const conditions = (
      (patch?.body as { conditions?: string[] }).conditions ?? []
    ).map((condition) => JSON.parse(condition))
    expect(conditions).toContainEqual({
      method: 'equal',
      attribute: 'autonomousSystemNumber',
      values: ['20598', '48955', '30900', '12345'],
    })
  })

  test('operator deletes a rule after confirming in the dialog', async ({
    page,
  }) => {
    const sent = await mockAppwriteApi(page, {
      impersonator: true,
      rules: [ISP_RULE],
    })

    await page.goto('/waf-rules', { waitUntil: 'domcontentloaded' })
    await page
      .getByRole('button', { name: `Actions for ${ISP_RULE.name}` })
      .click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Delete', exact: true })
      .click()

    await expect(page.getByText('No console WAF rules yet.')).toBeVisible({
      timeout: 30_000,
    })
    expect(
      sent.filter((r) => r.method === 'DELETE').map((r) => r.path),
    ).toEqual([`${RULES_PATH}/${ISP_RULE.$id}`])
  })
})

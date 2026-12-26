import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Add domain wizard on an organization at its custom domain limit.
 *
 * Before a project domain is added, the wizard registers its apex domain in the
 * organization. On Cloud, that request answers 402 `domain_limit_exceeded` once
 * the plan's domains are used up, and the wizard used to replace that with a
 * bare "Failed to register domain", leaving users nothing to act on. The Add
 * button also stayed enabled while the request ran, so repeated clicks sent
 * repeated requests and stacked toasts, and after a full page load the toast
 * itself painted underneath the fullscreen wizard.
 *
 * The API is mocked at the network layer with the response Cloud returns.
 */

const NOW = '2026-10-24T10:49:31.000+00:00'

const LIMIT_MESSAGE =
  'You have reached the maximum number of custom domains allowed for your plan. Please upgrade to increase the limit.'

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Personal projects',
  billingPlan: 'tier-0',
  billingEmail: ACCOUNT.email,
  status: 'active',
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT = {
  $id: 'proj0000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme',
  teamId: ORGANIZATION.$id,
  region: 'fra',
  status: 'active',
} satisfies Partial<Models.Project>

function corsHeaders(route: Route): Record<string, string> {
  return {
    'access-control-allow-origin': route.request().headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-headers': '*',
    'access-control-allow-methods': '*',
  }
}

/** Counts the organization domain requests the page sends. */
type Captured = { registrations: number }

async function mockAppwriteApi(page: Page, captured: Captured) {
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

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, {})
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/console/variables') return json(200, {})
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (apiPath === '/proxy/rules') return json(200, { total: 0, rules: [] })
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, {
        roles: ['owner'],
        scopes: ['projects.read', 'projects.write', 'rules.write'],
      })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT.$id}` ||
      apiPath === `/projects/${PROJECT.$id}/console-access`
    )
      return json(200, PROJECT)
    if (apiPath === '/domains' && request.method() === 'GET')
      return json(200, { total: 0, domains: [] })
    if (apiPath === '/domains' && request.method() === 'POST') {
      captured.registrations++
      await new Promise((resolve) => setTimeout(resolve, 500))
      return json(402, {
        message: LIMIT_MESSAGE,
        code: 402,
        type: 'domain_limit_exceeded',
        version: '1.0',
      })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })
}

test.describe('add domain wizard at the organization domain limit', () => {
  test('shows the plan limit error once', async ({ page }) => {
    const captured: Captured = { registrations: 0 }
    await mockAppwriteApi(page, captured)

    await page.goto(`/projects/${PROJECT.$id}/settings/domains/add`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByPlaceholder(/example\.com/)
      .fill('api.example.com', { timeout: 30_000 })

    const add = page.getByRole('button', { name: 'Add', exact: true })
    await add.click()
    await expect(add).toBeDisabled()
    await add.click({ force: true })

    await expect(page.getByText(LIMIT_MESSAGE)).toHaveCount(1)
    await expect
      .poll(() =>
        page.getByText(LIMIT_MESSAGE).evaluate((toast) => {
          const box = toast.getBoundingClientRect()
          const top = document.elementFromPoint(
            box.x + box.width / 2,
            box.y + box.height / 2,
          )
          return toast.contains(top)
        }),
      )
      .toBe(true)
    expect(captured.registrations).toBe(1)
  })
})

type MockDomainRecord = {
  $id: string
  $createdAt: string
  $updatedAt: string
  teamId: string
  domain: string
  nameservers: string
}

type MockRuleRecord = {
  $id: string
  $createdAt: string
  $updatedAt: string
  projectId: string
  domain: string
  type: string
  trigger: string
  status: string
  logs: string
  records: never[]
}

function matchesMockQuery(
  record: Record<string, unknown>,
  raw: string,
): boolean {
  const query = JSON.parse(raw) as {
    method: string
    attribute?: string
    values?: (string | Record<string, unknown>)[]
  }
  if (
    query.method === 'limit' ||
    query.method === 'offset' ||
    query.method === 'orderAsc' ||
    query.method === 'orderDesc'
  ) {
    return true
  }
  if (query.method === 'or') {
    return (query.values ?? []).some((inner) =>
      matchesMockQuery(
        record,
        typeof inner === 'string' ? inner : JSON.stringify(inner),
      ),
    )
  }
  if (!query.attribute) return true
  const actual = String(record[query.attribute] ?? '')
  const expected = String(query.values?.[0] ?? '')
  if (query.method === 'equal') return actual === expected
  if (query.method === 'endsWith') return actual.endsWith(expected)
  return true
}

function getQueryStrings(url: URL): string[] {
  // The SDK sends indexed keys: queries[0], queries[1], …
  const out: string[] = []
  for (const [key, value] of url.searchParams.entries()) {
    if (key === 'queries' || key.startsWith('queries[')) out.push(value)
  }
  return out
}

async function mockStatefulDomainApi(
  page: Page,
  initial: {
    domainLimit: number
    domains?: MockDomainRecord[]
    rules?: MockRuleRecord[]
    failFirstDomainDelete?: boolean
  },
) {
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin
  const domains: MockDomainRecord[] = [...(initial.domains ?? [])]
  const rules: MockRuleRecord[] = [...(initial.rules ?? [])]
  const createdDomains: string[] = []
  const deletedDomainIds: string[] = []
  const deletedRuleIds: string[] = []
  let domainSeq = 0
  let ruleSeq = 0
  let domainDeleteFailed = false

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

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, {})
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/console/variables') {
      return json(200, {
        _APP_DOMAIN_SITES: 'appwrite.network',
        _APP_DOMAIN_FUNCTIONS: 'fra.appwrite.run',
        _APP_DOMAIN_TARGET_CNAME: 'cloud.appwrite.io',
      })
    }
    if (apiPath === '/health/version') return json(200, { version: '2.0.0' })
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    ) {
      return json(200, {
        roles: ['owner'],
        scopes: [
          'projects.read',
          'projects.write',
          'domains.read',
          'domains.write',
          'rules.read',
          'rules.write',
        ],
      })
    }
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`) {
      return json(200, {
        $id: 'tier-0',
        name: 'Free',
        desc: '',
        order: 0,
        price: 0,
        selfService: true,
        domains: initial.domainLimit,
      })
    }
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT.$id}` ||
      apiPath === `/projects/${PROJECT.$id}/console-access`
    )
      return json(200, PROJECT)

    if (apiPath === '/domains' && request.method() === 'GET') {
      const queries = getQueryStrings(url)
      const matched = domains.filter((d) =>
        queries.every((q) => matchesMockQuery(d, q)),
      )
      return json(200, { total: matched.length, domains: matched })
    }
    if (apiPath === '/domains' && request.method() === 'POST') {
      if (domains.length >= initial.domainLimit) {
        return json(402, {
          message: LIMIT_MESSAGE,
          code: 402,
          type: 'domain_limit_exceeded',
          version: '1.0',
        })
      }
      const { domain, teamId } = request.postDataJSON() as {
        domain: string
        teamId: string
      }
      const created: MockDomainRecord = {
        $id: `dom-${++domainSeq}`,
        $createdAt: NOW,
        $updatedAt: NOW,
        teamId,
        domain,
        nameservers: 'external',
      }
      domains.push(created)
      createdDomains.push(domain)
      return json(201, created)
    }
    const domainMatch = apiPath.match(/^\/domains\/([^/]+)$/)
    if (domainMatch && request.method() === 'DELETE') {
      if (initial.failFirstDomainDelete && !domainDeleteFailed) {
        domainDeleteFailed = true
        return json(500, {
          message: 'Internal error',
          code: 500,
          type: 'general_unknown',
          version: '1.0',
        })
      }
      const id = decodeURIComponent(domainMatch[1])
      deletedDomainIds.push(id)
      const idx = domains.findIndex((d) => d.$id === id)
      if (idx >= 0) domains.splice(idx, 1)
      return route.fulfill({ status: 204, headers })
    }

    if (apiPath === '/proxy/rules' && request.method() === 'GET') {
      const queries = getQueryStrings(url)
      const matched = rules.filter((r) =>
        queries.every((q) => matchesMockQuery(r, q)),
      )
      return json(200, { total: matched.length, rules: matched })
    }
    if (apiPath === '/proxy/rules/api' && request.method() === 'POST') {
      const { domain } = request.postDataJSON() as { domain: string }
      const created: MockRuleRecord = {
        $id: `rule-${++ruleSeq}`,
        $createdAt: NOW,
        $updatedAt: NOW,
        projectId: PROJECT.$id,
        domain,
        type: 'api',
        trigger: 'manual',
        status: 'unverified',
        logs: '',
        records: [],
      }
      rules.push(created)
      return json(201, created)
    }
    const ruleMatch = apiPath.match(/^\/proxy\/rules\/([^/]+)$/)
    if (ruleMatch && request.method() === 'GET') {
      const id = decodeURIComponent(ruleMatch[1])
      const found = rules.find((r) => r.$id === id)
      return found
        ? json(200, found)
        : json(404, {
            message: 'Rule not found',
            code: 404,
            type: 'rule_not_found',
            version: '1.0',
          })
    }
    if (ruleMatch && request.method() === 'DELETE') {
      const id = decodeURIComponent(ruleMatch[1])
      deletedRuleIds.push(id)
      const idx = rules.findIndex((r) => r.$id === id)
      if (idx >= 0) rules.splice(idx, 1)
      return route.fulfill({ status: 204, headers })
    }

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return { domains, rules, createdDomains, deletedDomainIds, deletedRuleIds }
}

test.describe('add domain wizard Change button', () => {
  test('frees a newly registered apex slot so another domain can be added', async ({
    page,
  }) => {
    const state = await mockStatefulDomainApi(page, {
      domainLimit: 1,
      rules: [
        {
          $id: 'rule-lookalike',
          $createdAt: NOW,
          $updatedAt: NOW,
          projectId: PROJECT.$id,
          domain: 'api.notfirst.com',
          type: 'api',
          trigger: 'manual',
          status: 'verified',
          logs: '',
          records: [],
        },
      ],
    })

    await page.goto(`/projects/${PROJECT.$id}/settings/domains/add`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByPlaceholder(/example\.com/)
      .fill('api.first.com', { timeout: 30_000 })
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    expect(state.createdDomains).toEqual(['first.com'])

    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeVisible()

    await expect.poll(() => state.deletedDomainIds).toEqual(['dom-1'])
    expect(state.deletedRuleIds).toEqual(['rule-1'])
    expect(state.rules.map((r) => r.$id)).toEqual(['rule-lookalike'])

    await page.getByPlaceholder(/example\.com/).fill('api.second.com')
    const add = page.getByRole('button', { name: 'Add', exact: true })
    await expect(add).toBeEnabled()
    await add.click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    expect(state.createdDomains).toEqual(['first.com', 'second.com'])
    expect(state.domains.map((d) => d.domain)).toEqual(['second.com'])
  })

  test('leaves a pre-existing organization apex untouched', async ({
    page,
  }) => {
    const state = await mockStatefulDomainApi(page, {
      domainLimit: 1,
      domains: [
        {
          $id: 'dom-existing',
          $createdAt: NOW,
          $updatedAt: NOW,
          teamId: ORGANIZATION.$id,
          domain: 'existing.com',
          nameservers: 'appwrite',
        },
      ],
    })

    await page.goto(`/projects/${PROJECT.$id}/settings/domains/add`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByPlaceholder(/example\.com/)
      .fill('api.existing.com', { timeout: 30_000 })
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeVisible()

    expect(state.deletedRuleIds).toEqual(['rule-1'])
    expect(state.deletedDomainIds).toEqual([])
    expect(state.createdDomains).toEqual([])
    expect(state.domains.map((d) => d.$id)).toEqual(['dom-existing'])
  })

  test('retries apex cleanup when the first deletion fails', async ({
    page,
  }) => {
    const state = await mockStatefulDomainApi(page, {
      domainLimit: 1,
      failFirstDomainDelete: true,
    })

    await page.goto(`/projects/${PROJECT.$id}/settings/domains/add`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByPlaceholder(/example\.com/)
      .fill('api.first.com', { timeout: 30_000 })
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect.poll(() => state.deletedRuleIds).toEqual(['rule-1'])
    // The rule is gone, but the apex cleanup failed: the wizard stays on
    // the verify step so Change can retry the cleanup.
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeHidden()
    expect(state.deletedDomainIds).toEqual([])
    expect(state.domains.map((d) => d.domain)).toEqual(['first.com'])

    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeVisible()

    // The rule was deleted once only; the retry cleaned up the apex.
    expect(state.deletedRuleIds).toEqual(['rule-1'])
    expect(state.deletedDomainIds).toEqual(['dom-1'])
    expect(state.domains).toEqual([])

    await page.getByPlaceholder(/example\.com/).fill('api.second.com')
    const add = page.getByRole('button', { name: 'Add', exact: true })
    await expect(add).toBeEnabled()
    await add.click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    expect(state.createdDomains).toEqual(['first.com', 'second.com'])
    expect(state.domains.map((d) => d.domain)).toEqual(['second.com'])
  })

  test('keeps an apex tracked while another rule uses it, freeing it on a later change', async ({
    page,
  }) => {
    const state = await mockStatefulDomainApi(page, {
      domainLimit: 2,
      rules: [
        {
          $id: 'rule-sameapex',
          $createdAt: NOW,
          $updatedAt: NOW,
          projectId: PROJECT.$id,
          domain: 'api.first.com',
          type: 'api',
          trigger: 'manual',
          status: 'verified',
          logs: '',
          records: [],
        },
      ],
    })

    await page.goto(`/projects/${PROJECT.$id}/settings/domains/add`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByPlaceholder(/example\.com/)
      .fill('api.first.com', { timeout: 30_000 })
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()
    expect(state.createdDomains).toEqual(['first.com'])

    // The seeded rule still uses first.com, so Change deletes only the
    // wizard's rule and keeps the apex (and its tracking) for later.
    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeVisible()
    expect(state.deletedRuleIds).toEqual(['rule-1'])
    expect(state.deletedDomainIds).toEqual([])
    expect(state.domains.map((d) => d.domain)).toEqual(['first.com'])

    // Remove the seeded rule directly, then add and change the same domain
    // again in this wizard: the retained tracking now frees the apex.
    await page.evaluate(async () => {
      const res = await fetch('/v1/proxy/rules/rule-sameapex', {
        method: 'DELETE',
      })
      if (!res.ok) throw new Error(`seeded rule delete failed: ${res.status}`)
    })

    await page.getByPlaceholder(/example\.com/).fill('api.first.com')
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Change', exact: true }),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Change', exact: true }).click()
    await expect(
      page.getByRole('button', { name: 'Add', exact: true }),
    ).toBeVisible()

    expect(state.deletedRuleIds).toEqual(['rule-1', 'rule-2'])
    expect(state.deletedDomainIds).toEqual(['dom-1'])
    expect(state.domains).toEqual([])
  })
})

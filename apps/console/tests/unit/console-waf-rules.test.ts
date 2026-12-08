import {
  afterAll,
  afterEach,
  beforeAll,
  describe,
  expect,
  test,
} from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { cleanup, render, waitFor } from '@testing-library/react'
import { createElement } from 'react'
import { WafRuleAction, type Models } from '@appwrite.io/console'
import {
  createConsoleWafRule,
  deleteConsoleWafRule,
  fetchConsoleWafRules,
  updateConsoleWafRule,
  useConsoleWafRules,
  useUpdateConsoleWafRule,
  type UpdateConsoleWafRuleInput,
} from '@/lib/react-query/hooks/waf'
import {
  draftsFromParsedConditions,
  fitsConditionsBuilder,
  parseFirewallConditions,
  serializeFirewallConditions,
} from '@/lib/firewall/conditions'
import {
  ruleChanges,
  ruleFormValues,
} from '@/components/pages/waf-rules/RuleForm'
import type { FirewallRule } from '@/lib/firewall/types'

type Sent = {
  method: string
  path: string
  /** `X-Appwrite-Project` on the request. */
  project: string | null
  queries: Record<string, unknown>[]
  body: unknown
}

const sent: Sent[] = []
let respond: (request: Sent) => Promise<Response>
const originalFetch = globalThis.fetch

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  })
}

function interceptFetch() {
  globalThis.fetch = (async (input: unknown, init?: RequestInit) => {
    const url = new URL(String(input))
    const request = {
      method: (init?.method ?? 'GET').toUpperCase(),
      path: url.pathname,
      project: new Headers(init?.headers).get('x-appwrite-project'),
      queries: [...url.searchParams.entries()]
        .filter(([key]) => key.startsWith('queries['))
        .map(([, value]) => JSON.parse(value)),
      body: typeof init?.body === 'string' ? JSON.parse(init.body) : undefined,
    }
    sent.push(request)
    return respond(request)
  }) as typeof fetch
}

/** A rule as cloud stores it: the shape of the reviewed console catalog. */
function storedRule(overrides: Partial<FirewallRule> = {}): FirewallRule {
  return {
    $id: 'console-block-proxy-asn-signup',
    $createdAt: '2026-12-01T00:00:00.000+00:00',
    $updatedAt: '2026-12-01T00:00:00.000+00:00',
    name: 'Block sign-ups from bot proxy ASNs',
    description: '',
    teamId: '',
    projectId: 'console',
    resourceType: 'api',
    resourceId: '',
    action: WafRuleAction.Deny,
    priority: 3,
    enabled: true,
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
    config: {},
    ...overrides,
  }
}

/** A sign-in rate limit with a weekday schedule, as the API returns it. */
function rateLimitRule(
  overrides: Partial<Models.WafRuleRateLimit> = {},
): Models.WafRuleRateLimit {
  return {
    ...storedRule({
      $id: 'console-rate-limit-sessions',
      name: 'Rate limit sign-ins',
      action: WafRuleAction.RateLimit,
      conditions: [
        {
          method: 'equal',
          attribute: 'path',
          values: ['/v1/account/sessions'],
        },
      ],
      schedule: {
        mode: 'weekly',
        days: [1, 2, 3, 4, 5],
        startTime: '09:00',
        endTime: '17:00',
        timezone: 'UTC',
      },
    }),
    limit: 10,
    interval: 60,
    key: 'ip',
    strategy: 'fixedWindow',
    maxBucketSize: 0,
    ...overrides,
  } as Models.WafRuleRateLimit
}

const SINGLE_VALUE_CONDITIONS = [
  {
    method: 'and',
    values: [
      { method: 'equal', attribute: 'method', values: ['POST'] },
      { method: 'equal', attribute: 'path', values: ['/v1/account'] },
    ],
  },
]

beforeAll(() => {
  interceptFetch()
})

afterEach(() => {
  sent.length = 0
})

afterAll(() => {
  globalThis.fetch = originalFetch
})

describe('console WAF rule requests', () => {
  test('list reads the rules from the WAF API as the console project', async () => {
    const rule = storedRule()
    respond = async () => json({ total: 1, rules: [rule] })

    const list = await fetchConsoleWafRules()

    expect(
      sent.map(({ method, path, project }) => ({ method, path, project })),
    ).toEqual([{ method: 'GET', path: '/v1/waf/rules', project: 'console' }])
    expect(list.rules.map((r) => r.$id)).toEqual([rule.$id])
  })

  test('list reads every page, lowest priority first', async () => {
    const rules = Array.from({ length: 101 }, (_, index) =>
      storedRule({ $id: `rule-${index}`, priority: index }),
    )
    respond = async ({ queries }) => {
      const limit = queries.find((q) => q.method === 'limit')!
        .values as number[]
      const offset = queries.find((q) => q.method === 'offset')!
        .values as number[]
      return json({
        total: rules.length,
        rules: rules.slice(offset[0], offset[0] + limit[0]),
      })
    }

    const list = await fetchConsoleWafRules()

    expect(list.rules.map((r) => r.$id)).toEqual(rules.map((r) => r.$id))
    expect(sent).toHaveLength(2)
    expect(sent[0].queries).toContainEqual({
      method: 'orderAsc',
      attribute: 'priority',
    })
  })

  test('list stops at the total when the last page is full', async () => {
    const rules = Array.from({ length: 100 }, (_, index) =>
      storedRule({ $id: `rule-${index}`, priority: index }),
    )
    respond = async () => json({ total: rules.length, rules })

    const list = await fetchConsoleWafRules()

    expect(list.rules).toHaveLength(100)
    expect(sent).toHaveLength(1)
  })

  test('create sends the rate-limit fields to the rate-limit endpoint', async () => {
    respond = async () => json(rateLimitRule(), 201)

    await createConsoleWafRule({
      ruleId: 'console-rate-limit-sessions',
      action: WafRuleAction.RateLimit,
      name: 'Rate limit sign-ins',
      conditions: [
        '{"method":"equal","attribute":"path","values":["/v1/account/sessions"]}',
      ],
      limit: 10,
      interval: 60,
      key: 'ip',
      strategy: 'slidingWindow',
    })

    expect(sent).toHaveLength(1)
    expect(sent[0]).toMatchObject({
      method: 'POST',
      path: '/v1/waf/rules/rate-limit',
      project: 'console',
      body: {
        ruleId: 'console-rate-limit-sessions',
        resourceType: 'api',
        name: 'Rate limit sign-ins',
        limit: 10,
        interval: 60,
        key: 'ip',
        strategy: 'slidingWindow',
      },
    })
  })

  test('update patches only the fields it is given, at the action path', async () => {
    respond = async () => json(storedRule({ enabled: false }))

    await updateConsoleWafRule({
      ruleId: 'rule.with.dots',
      action: WafRuleAction.Deny,
      enabled: false,
    })

    expect(sent).toEqual([
      {
        method: 'PATCH',
        path: '/v1/waf/rules/deny/rule.with.dots',
        project: 'console',
        queries: [],
        body: { enabled: false },
      },
    ])
  })

  test('delete removes the rule at its path', async () => {
    respond = async () => new Response(null, { status: 204 })

    await deleteConsoleWafRule('console-block-path')

    expect(
      sent.map(({ method, path, project }) => ({ method, path, project })),
    ).toEqual([
      {
        method: 'DELETE',
        path: '/v1/waf/rules/console-block-path',
        project: 'console',
      },
    ])
  })
})

describe('console WAF rule edits', () => {
  test('a rule with several values per condition fits the builder and saves them all', () => {
    const { conditions } = storedRule()

    expect(fitsConditionsBuilder(conditions)).toBe(true)
    const saved = serializeFirewallConditions(
      draftsFromParsedConditions(parseFirewallConditions(conditions)),
    ).map((condition) => JSON.parse(condition))
    expect(saved).toEqual([
      { method: 'equal', attribute: 'method', values: ['POST'] },
      { method: 'equal', attribute: 'path', values: ['/v1/account'] },
      {
        method: 'equal',
        attribute: 'autonomousSystemNumber',
        values: ['20598', '48955', '30900'],
      },
    ])
  })

  test('several values on an operator that reads only the first do not fit', () => {
    expect(
      fitsConditionsBuilder([
        { method: 'startsWith', attribute: 'path', values: ['/v1/a', '/v1/b'] },
      ]),
    ).toBe(false)
  })

  test('an or group does not fit the builder', () => {
    expect(
      fitsConditionsBuilder([
        { method: 'or', values: SINGLE_VALUE_CONDITIONS[0].values },
      ]),
    ).toBe(false)
  })

  test('an untouched rule with several values per condition changes nothing', () => {
    const rule = storedRule()

    expect(ruleChanges(rule, ruleFormValues(rule, 'Asia/Kolkata'))).toEqual({})
  })

  test('an untouched rate-limit rule with a schedule changes nothing', () => {
    const rule = rateLimitRule()

    expect(ruleChanges(rule, ruleFormValues(rule, 'Asia/Kolkata'))).toEqual({})
  })

  test('changing the request limit sends only the limit', () => {
    const rule = rateLimitRule()
    const values = ruleFormValues(rule)

    const changes = ruleChanges(rule, {
      ...values,
      actionFields: { ...values.actionFields, limit: 5 },
    })

    expect(changes).toEqual({ limit: 5 })
  })

  test('switching the schedule off removes it', () => {
    const rule = rateLimitRule()
    const values = ruleFormValues(rule)

    const changes = ruleChanges(rule, {
      ...values,
      schedule: { ...values.schedule, enabled: false },
    })

    expect(changes).toEqual({ schedule: {} })
  })

  test('renaming a rule the builder cannot hold leaves its conditions out', () => {
    const rule = storedRule({
      conditions: [{ method: 'or', values: SINGLE_VALUE_CONDITIONS[0].values }],
    })
    const values = ruleFormValues(rule)
    expect(values.conditions).toBeNull()

    const changes = ruleChanges(rule, { ...values, name: 'Block proxy ASNs' })

    expect(changes).toEqual({ name: 'Block proxy ASNs' })
  })

  test('changing a condition sends the conditions only', () => {
    const rule = storedRule({ conditions: SINGLE_VALUE_CONDITIONS })
    const values = ruleFormValues(rule)

    const changes = ruleChanges(rule, {
      ...values,
      conditions: [
        { id: 'a', attribute: 'method', operator: 'equal', value: 'POST' },
        { id: 'b', attribute: 'path', operator: 'equal', value: '/v1/teams' },
      ],
    })

    expect(changes).toEqual({
      conditions: [
        '{"method":"equal","attribute":"method","values":["POST"]}',
        '{"method":"equal","attribute":"path","values":["/v1/teams"]}',
      ],
    })
  })
})

describe('console WAF rule toggle', () => {
  const key = ['firewall-rules', 'console']
  const PROXY_ASN_ID = 'console-block-proxy-asn-signup'
  const ISP_ID = 'console-block-sneaker-server-isp'

  beforeAll(() => {
    GlobalRegistrator.register()
    // happy-dom installs its own fetch; the requests still go through ours.
    interceptFetch()
  })

  afterAll(async () => {
    cleanup()
    await GlobalRegistrator.unregister()
  })

  function mountToggle(queryClient: QueryClient) {
    let update:
      | ((params: UpdateConsoleWafRuleInput) => Promise<unknown>)
      | undefined
    // Reads the list the way the page does, so an invalidation refetches it.
    function Toggle() {
      useConsoleWafRules()
      update = useUpdateConsoleWafRule().mutateAsync
      return null
    }
    render(
      createElement(
        QueryClientProvider,
        { client: queryClient },
        createElement(Toggle),
      ),
    )
    return (params: UpdateConsoleWafRuleInput) => update!(params)
  }

  function enabledInCache(queryClient: QueryClient, ruleId = PROXY_ASN_ID) {
    return queryClient
      .getQueryData<Models.WafRuleList>(key)
      ?.rules.find((rule) => rule.$id === ruleId)?.enabled
  }

  test('shows the new state while the request runs and restores it on failure', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData<Models.WafRuleList>(key, {
      total: 1,
      rules: [storedRule()],
    })
    let failUpdate: () => void = () => {}
    let answerList: () => void = () => {}
    respond = ({ method }) =>
      new Promise((resolve) => {
        if (method === 'PATCH') {
          failUpdate = () =>
            resolve(json({ message: 'Rule not found', code: 404 }, 404))
        } else {
          answerList = () => resolve(json({ total: 1, rules: [storedRule()] }))
        }
      })
    const update = mountToggle(queryClient)

    const request = update({
      ruleId: PROXY_ASN_ID,
      action: WafRuleAction.Deny,
      enabled: false,
    }).catch(() => 'failed')

    await waitFor(() => expect(sent.map((r) => r.method)).toEqual(['PATCH']))
    expect(enabledInCache(queryClient)).toBe(false)

    failUpdate()
    // Rolled back before the list is read again.
    await waitFor(() => {
      expect(enabledInCache(queryClient)).toBe(true)
      expect(sent.map((r) => r.method)).toEqual(['PATCH', 'GET'])
    })

    answerList()
    expect(await request).toBe('failed')
  })

  test('reads the list again once the update lands', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData<Models.WafRuleList>(key, {
      total: 1,
      rules: [storedRule()],
    })
    respond = async ({ method }) =>
      method === 'PATCH'
        ? json(storedRule({ enabled: false }))
        : json({ total: 1, rules: [storedRule({ enabled: false })] })
    const update = mountToggle(queryClient)

    await update({
      ruleId: PROXY_ASN_ID,
      action: WafRuleAction.Deny,
      enabled: false,
    })

    await waitFor(() =>
      expect(sent.map((r) => r.method)).toEqual(['PATCH', 'GET']),
    )
    expect(enabledInCache(queryClient)).toBe(false)
  })

  test('a failed toggle does not undo another rule still in flight', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData<Models.WafRuleList>(key, {
      total: 2,
      rules: [storedRule({ $id: ISP_ID, priority: 1 }), storedRule()],
    })
    const failures: Record<string, () => void> = {}
    respond = ({ method, path }) =>
      new Promise((resolve) => {
        if (method === 'PATCH') {
          failures[path.split('/').pop()!] = () =>
            resolve(json({ message: 'Server error', code: 500 }, 500))
        } else {
          resolve(json({ total: 0, rules: [] }))
        }
      })
    const update = mountToggle(queryClient)

    const isp = update({
      ruleId: ISP_ID,
      action: WafRuleAction.Deny,
      enabled: false,
    }).catch(() => 'failed')
    const proxy = update({
      ruleId: PROXY_ASN_ID,
      action: WafRuleAction.Deny,
      enabled: false,
    }).catch(() => 'failed')
    await waitFor(() => expect(Object.keys(failures).length).toBe(2))

    failures[ISP_ID]()
    expect(await isp).toBe('failed')
    expect(enabledInCache(queryClient, ISP_ID)).toBe(true)
    expect(enabledInCache(queryClient, PROXY_ASN_ID)).toBe(false)

    failures[PROXY_ASN_ID]()
    expect(await proxy).toBe('failed')
  })
})

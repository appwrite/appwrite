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
import { WafRuleAction } from '@appwrite.io/console'
import {
  deleteConsoleWafRule,
  listConsoleWafRules,
  updateConsoleWafRule,
  useConsoleWafRules,
  useUpdateConsoleWafRule,
  type ConsoleWafRuleList,
  type UpdateConsoleWafRuleParams,
} from '@/lib/react-query/hooks/manager'
import {
  draftsFromParsedConditions,
  fitsConditionsBuilder,
  parseFirewallConditions,
  serializeFirewallConditions,
} from '@/lib/firewall/conditions'
import { ruleChanges } from '@/components/pages/waf-rules/RuleForm'
import type { FirewallRule } from '@/lib/firewall/types'

type Sent = { method: string; path: string; body: unknown }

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
  test('list reads every console rule from the Manager API', async () => {
    const rule = storedRule()
    respond = async () => json({ total: 1, rules: [rule] })

    const list = await listConsoleWafRules()

    expect(sent).toEqual([
      { method: 'GET', path: '/v1/manager/console-waf-rules', body: undefined },
    ])
    expect(list.rules.map((r) => r.$id)).toEqual([rule.$id])
  })

  test('update patches only the fields it is given, at the rule path', async () => {
    respond = async () => json(storedRule({ enabled: false }))

    await updateConsoleWafRule({ ruleId: 'rule.with.dots', enabled: false })

    expect(sent).toEqual([
      {
        method: 'PATCH',
        path: '/v1/manager/console-waf-rules/rule.with.dots',
        body: { enabled: false },
      },
    ])
  })

  test('delete removes the rule at its path', async () => {
    respond = async () => new Response(null, { status: 204 })

    await deleteConsoleWafRule({ ruleId: 'console-block-path' })

    expect(sent.map(({ method, path }) => ({ method, path }))).toEqual([
      {
        method: 'DELETE',
        path: '/v1/manager/console-waf-rules/console-block-path',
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

  test('an untouched rule with several values per condition changes nothing', () => {
    const rule = storedRule()

    const changes = ruleChanges(rule, {
      name: rule.name,
      description: rule.description,
      priority: rule.priority,
      enabled: rule.enabled,
      conditions: draftsFromParsedConditions(
        parseFirewallConditions(rule.conditions),
      ),
      config: undefined,
    })

    expect(changes).toEqual({})
  })

  test('an or group does not fit the builder', () => {
    expect(
      fitsConditionsBuilder([
        { method: 'or', values: SINGLE_VALUE_CONDITIONS[0].values },
      ]),
    ).toBe(false)
  })

  test('single-value conditions in an and group fit the builder', () => {
    expect(fitsConditionsBuilder(SINGLE_VALUE_CONDITIONS)).toBe(true)
  })

  test('renaming a rule the builder cannot hold leaves its conditions out', () => {
    const rule = storedRule({
      conditions: [{ method: 'or', values: SINGLE_VALUE_CONDITIONS[0].values }],
    })

    const changes = ruleChanges(rule, {
      name: 'Block proxy ASNs',
      description: '',
      priority: rule.priority,
      enabled: rule.enabled,
      conditions: null,
      config: undefined,
    })

    expect(changes).toEqual({ name: 'Block proxy ASNs' })
  })

  test('an untouched form changes nothing', () => {
    const rule = storedRule({ conditions: SINGLE_VALUE_CONDITIONS })

    const changes = ruleChanges(rule, {
      name: rule.name,
      description: rule.description,
      priority: rule.priority,
      enabled: rule.enabled,
      conditions: [
        { id: 'a', attribute: 'method', operator: 'equal', value: 'POST' },
        { id: 'b', attribute: 'path', operator: 'equal', value: '/v1/account' },
      ],
      config: undefined,
    })

    expect(changes).toEqual({})
  })

  test('changing a condition and the config sends both', () => {
    const rule = storedRule({ conditions: SINGLE_VALUE_CONDITIONS })

    const changes = ruleChanges(rule, {
      name: rule.name,
      description: rule.description,
      priority: rule.priority,
      enabled: rule.enabled,
      conditions: [
        { id: 'a', attribute: 'method', operator: 'equal', value: 'POST' },
        { id: 'b', attribute: 'path', operator: 'equal', value: '/v1/teams' },
      ],
      config: { limit: 10 },
    })

    expect(changes).toEqual({
      conditions: [
        '{"method":"equal","attribute":"method","values":["POST"]}',
        '{"method":"equal","attribute":"path","values":["/v1/teams"]}',
      ],
      config: { limit: 10 },
    })
  })
})

describe('console WAF rule toggle', () => {
  const key = ['manager-console-waf-rules']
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
      | ((params: UpdateConsoleWafRuleParams) => Promise<unknown>)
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
    return (params: UpdateConsoleWafRuleParams) => update!(params)
  }

  function enabledInCache(queryClient: QueryClient, ruleId = PROXY_ASN_ID) {
    return queryClient
      .getQueryData<ConsoleWafRuleList>(key)
      ?.rules.find((rule) => rule.$id === ruleId)?.enabled
  }

  test('shows the new state while the request runs and restores it on failure', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData<ConsoleWafRuleList>(key, {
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
      ruleId: 'console-block-proxy-asn-signup',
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
    queryClient.setQueryData<ConsoleWafRuleList>(key, {
      total: 1,
      rules: [storedRule()],
    })
    respond = async ({ method }) =>
      method === 'PATCH'
        ? json(storedRule({ enabled: false }))
        : json({ total: 1, rules: [storedRule({ enabled: false })] })
    const update = mountToggle(queryClient)

    await update({ ruleId: 'console-block-proxy-asn-signup', enabled: false })

    await waitFor(() =>
      expect(sent.map((r) => r.method)).toEqual(['PATCH', 'GET']),
    )
    expect(enabledInCache(queryClient)).toBe(false)
  })

  test('a failed toggle does not undo another rule still in flight', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData<ConsoleWafRuleList>(key, {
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

    const isp = update({ ruleId: ISP_ID, enabled: false }).catch(() => 'failed')
    const proxy = update({ ruleId: PROXY_ASN_ID, enabled: false }).catch(
      () => 'failed',
    )
    await waitFor(() => expect(Object.keys(failures).length).toBe(2))

    failures[ISP_ID]()
    expect(await isp).toBe('failed')
    expect(enabledInCache(queryClient, ISP_ID)).toBe(true)
    expect(enabledInCache(queryClient, PROXY_ASN_ID)).toBe(false)

    failures[PROXY_ASN_ID]()
    expect(await proxy).toBe('failed')
  })
})

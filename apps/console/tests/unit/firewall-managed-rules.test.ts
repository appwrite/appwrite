import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { Client } from '@appwrite.io/console'
import * as actualSdk from '@/lib/appwrite/sdk'
import {
  managedRuleResourceTypeLabel,
  parseManagedRuleList,
  withManagedRule,
  type FirewallManagedRule,
} from '@/lib/firewall/managed-rules'

const SCANNER_RULE: FirewallManagedRule = {
  $id: 'managed-scanner-probes-sites',
  name: 'Scanner probes',
  description: 'Denies requests for .php, .env and .git paths on sites.',
  resourceTypes: ['sites'],
  enabled: true,
}

describe('parseManagedRuleList', () => {
  test('keeps a well-formed response as it is', () => {
    expect(
      parseManagedRuleList({ total: 1, managedRules: [SCANNER_RULE] }),
    ).toEqual({ total: 1, managedRules: [SCANNER_RULE] })
  })

  test('treats a rule without an enabled flag as on', () => {
    const [rule] = parseManagedRuleList({
      managedRules: [{ ...SCANNER_RULE, enabled: undefined }],
    }).managedRules
    expect(rule?.enabled).toBe(true)
  })

  test('drops entries without an id and defaults the rest', () => {
    const list = parseManagedRuleList({
      managedRules: [{ name: 'No id' }, { $id: 'bare' }, null],
    })
    expect(list).toEqual({
      total: 1,
      managedRules: [
        {
          $id: 'bare',
          name: 'bare',
          description: '',
          resourceTypes: [],
          enabled: true,
        },
      ],
    })
  })

  test('is empty for a body that is not a list', () => {
    expect(parseManagedRuleList(undefined)).toEqual({
      total: 0,
      managedRules: [],
    })
  })
})

describe('withManagedRule', () => {
  test('replaces only the updated rule', () => {
    const other = { ...SCANNER_RULE, $id: 'other' }
    const list = { total: 2, managedRules: [SCANNER_RULE, other] }
    const updated = withManagedRule(list, { ...SCANNER_RULE, enabled: false })
    expect(updated.managedRules.map((rule) => rule.enabled)).toEqual([
      false,
      true,
    ])
    expect(updated.managedRules[1]).toBe(other)
  })
})

describe('managedRuleResourceTypeLabel', () => {
  test('names the known resource types and passes others through', () => {
    expect(managedRuleResourceTypeLabel('sites')).toBe('Sites')
    expect(managedRuleResourceTypeLabel('functions')).toBe('Functions')
    expect(managedRuleResourceTypeLabel('api')).toBe('API')
    expect(managedRuleResourceTypeLabel('buckets')).toBe('buckets')
  })
})

describe('managed rules API', () => {
  // Copy the real module now: the namespace import is live and points at the mock once it is set.
  const realSdk = { ...actualSdk }
  const realFetch = globalThis.fetch
  const ENDPOINT = 'https://fra.cloud.appwrite.io/v1'
  const PROJECT_ID = 'proj1'

  type Sent = { method: string; url: string; body: unknown }

  /** A real SDK client whose requests are answered by `respond`. */
  function serve(respond: (sent: Sent) => { status: number; body: unknown }) {
    const sent: Sent[] = []
    globalThis.fetch = (async (
      input: RequestInfo | URL,
      init?: RequestInit,
    ) => {
      const request = {
        method: (init?.method ?? 'GET').toUpperCase(),
        url: String(input),
        body: init?.body ? JSON.parse(String(init.body)) : undefined,
      }
      sent.push(request)
      const { status, body } = respond(request)
      return new Response(JSON.stringify(body), {
        status,
        headers: { 'content-type': 'application/json' },
      })
    }) as typeof fetch
    const client = new Client().setEndpoint(ENDPOINT).setProject(PROJECT_ID)
    mock.module('@/lib/appwrite/sdk', () => ({
      ...realSdk,
      sdk: { forProject: () => ({ client }) },
    }))
    return sent
  }

  afterEach(() => {
    globalThis.fetch = realFetch
  })

  afterAll(() => {
    mock.module('@/lib/appwrite/sdk', () => realSdk)
  })

  test('lists the managed rules', async () => {
    const sent = serve(() => ({
      status: 200,
      body: { total: 1, managedRules: [SCANNER_RULE] },
    }))
    const { fetchFirewallManagedRules } = await import(
      '@/lib/react-query/hooks/waf'
    )

    expect(await fetchFirewallManagedRules(PROJECT_ID)).toEqual({
      total: 1,
      managedRules: [SCANNER_RULE],
    })
    expect(sent).toHaveLength(1)
    expect(sent[0]?.method).toBe('GET')
    expect(new URL(sent[0]!.url).pathname).toBe('/v1/waf/managed-rules')
  })

  test('is null when Cloud has no managed rules endpoint', async () => {
    serve(() => ({
      status: 404,
      body: {
        message:
          'Route not found. Please ensure the endpoint is configured correctly and that the API route is valid for this SDK version.',
        code: 404,
        type: 'general_route_not_found',
        version: '1.8.0',
      },
    }))
    const { fetchFirewallManagedRules } = await import(
      '@/lib/react-query/hooks/waf'
    )

    expect(await fetchFirewallManagedRules(PROJECT_ID)).toBeNull()
  })

  test('surfaces any other failure', async () => {
    serve(() => ({
      status: 500,
      body: {
        message: 'Server Error',
        code: 500,
        type: 'general_unknown',
        version: '1.8.0',
      },
    }))
    const { fetchFirewallManagedRules } = await import(
      '@/lib/react-query/hooks/waf'
    )

    await expect(fetchFirewallManagedRules(PROJECT_ID)).rejects.toThrow(
      'Server Error',
    )
  })

  test('turning a rule off patches that rule and returns it', async () => {
    const sent = serve(({ body }) => ({
      status: 200,
      body: { ...SCANNER_RULE, ...(body as object) },
    }))
    const { updateFirewallManagedRule } = await import(
      '@/lib/react-query/hooks/waf'
    )

    const updated = await updateFirewallManagedRule(
      PROJECT_ID,
      SCANNER_RULE.$id,
      false,
    )

    expect(updated).toEqual({ ...SCANNER_RULE, enabled: false })
    expect(sent).toHaveLength(1)
    expect(sent[0]?.method).toBe('PATCH')
    expect(new URL(sent[0]!.url).pathname).toBe(
      `/v1/waf/managed-rules/${SCANNER_RULE.$id}`,
    )
    expect(sent[0]?.body).toEqual({ enabled: false })
  })
})

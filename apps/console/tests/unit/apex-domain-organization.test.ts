import { afterAll, describe, expect, mock, test } from 'bun:test'
import * as actualSdk from '@/lib/appwrite/sdk'
import { queryClient } from '@/lib/react-query/query-client'
import {
  ensureApexDomainInOrganization,
  isApexDomainInUse,
} from '@/lib/utils/proxy-domains'

function matchesDomainQuery(domain: string, raw: string): boolean {
  const query = JSON.parse(raw) as {
    method: string
    attribute?: string
    values?: (string | Record<string, unknown>)[]
  }
  if (query.method === 'limit') return true
  if (query.method === 'or') {
    return (query.values ?? []).some((inner) =>
      matchesDomainQuery(
        domain,
        typeof inner === 'string' ? inner : JSON.stringify(inner),
      ),
    )
  }
  if (query.attribute !== 'domain') return true
  const value = String(query.values?.[0] ?? '')
  if (query.method === 'equal') return domain === value
  if (query.method === 'endsWith') return domain.endsWith(value)
  throw new Error(`Unexpected query method: ${query.method}`)
}

describe('ensureApexDomainInOrganization', () => {
  // Copy the real module now: the namespace import is live and points at the mock once it is set.
  const realSdk = { ...actualSdk }

  afterAll(() => {
    queryClient.removeQueries({ queryKey: ['console-variables'] })
    mock.module('@/lib/appwrite/sdk', () => realSdk)
  })

  function mockCloud(
    variables?: () => Promise<object>,
    regional?: Record<string, () => Promise<object>>,
    options?: {
      existingDomains?: { $id: string; domain: string }[]
      createError?: { type: string; message?: string }
      ruleDomains?: string[]
    },
  ) {
    queryClient.removeQueries({ queryKey: ['console-variables'] })
    const created: string[] = []
    const listRuleQueries: string[][] = []
    const domains = {
      list: async () => ({ domains: options?.existingDomains ?? [] }),
      create: async ({ domain }: { domain: string }) => {
        if (options?.createError) throw options.createError
        created.push(domain)
        return { $id: `dom-${created.length}`, domain }
      },
    }
    const console = {
      console: {
        variables:
          variables ??
          (async () => ({
            _APP_DOMAIN_SITES: 'appwrite.network',
            _APP_DOMAIN_FUNCTIONS: 'fra.appwrite.run',
          })),
      },
      domains,
    }
    mock.module('@/lib/appwrite/sdk', () => ({
      ...actualSdk,
      getBaseEndpoint: () => 'https://cloud.appwrite.io/v1',
      sdk: {
        forConsole: console,
        forConsoleIn: (region: string) =>
          regional?.[region]
            ? { console: { variables: regional[region] }, domains }
            : console,
        forProject: () => ({
          proxy: {
            listRules: async ({ queries }: { queries: string[] }) => {
              listRuleQueries.push(queries)
              const matched = (options?.ruleDomains ?? []).filter((domain) =>
                queries.every((q) => matchesDomainQuery(domain, q)),
              )
              return { total: matched.length, rules: [] }
            },
          },
        }),
      },
    }))
    return { created, listRuleQueries }
  }

  test('does not register a zone Appwrite serves', async () => {
    const { created } = mockCloud()
    expect(
      await ensureApexDomainInOrganization('team1', 'myapp.appwrite.network'),
    ).toBeNull()
    expect(
      await ensureApexDomainInOrganization('team1', 'fn.fra.appwrite.run'),
    ).toBeNull()
    expect(created).toEqual([])
  })

  test("reads the zones of the project's region", async () => {
    const { created } = mockCloud(undefined, {
      sfo: async () => ({
        _APP_DOMAIN_SITES: 'appwrite.network',
        _APP_DOMAIN_FUNCTIONS: 'sfo.appwrite.run',
      }),
    })
    expect(
      await ensureApexDomainInOrganization('team1', 'fn.sfo.appwrite.run', {
        region: 'sfo',
      }),
    ).toBeNull()
    expect(created).toEqual([])
  })

  test('does not register appwrite.site, a later sites zone', async () => {
    const { created } = mockCloud()
    expect(
      await ensureApexDomainInOrganization('team1', 'myapp.appwrite.site'),
    ).toBeNull()
    expect(created).toEqual([])
  })

  test('registers a domain that only ends like a zone Appwrite serves', async () => {
    const { created } = mockCloud()
    const result = await ensureApexDomainInOrganization(
      'team1',
      'app.evil-appwrite.network',
    )
    expect(created).toEqual(['evil-appwrite.network'])
    expect(result).toMatchObject({
      $id: 'dom-1',
      domain: 'evil-appwrite.network',
    })
  })

  test('still registers a custom domain when the variables fail to load', async () => {
    const { created } = mockCloud(async () => {
      throw new Error('Network request failed')
    })
    const result = await ensureApexDomainInOrganization(
      'team1',
      'app.example.com',
    )
    expect(created).toEqual(['example.com'])
    expect(result).toMatchObject({ $id: 'dom-1', domain: 'example.com' })
  })

  test('does not register a Cloud zone when the variables fail to load', async () => {
    const { created } = mockCloud(async () => {
      throw new Error('Network request failed')
    })
    await ensureApexDomainInOrganization('team1', 'myapp.appwrite.network')
    await ensureApexDomainInOrganization('team1', 'fn.fra.appwrite.run')
    await ensureApexDomainInOrganization('team1', 'fn.appwrite.global')
    expect(created).toEqual([])
  })

  test('returns null when the apex already exists in the organization', async () => {
    const { created } = mockCloud(undefined, undefined, {
      existingDomains: [{ $id: 'existing-1', domain: 'example.com' }],
    })
    expect(
      await ensureApexDomainInOrganization('team1', 'api.example.com'),
    ).toBeNull()
    expect(created).toEqual([])
  })

  test('returns null when create reports domain_already_exists', async () => {
    mockCloud(undefined, undefined, {
      createError: { type: 'domain_already_exists' },
    })
    expect(
      await ensureApexDomainInOrganization('team1', 'api.example.com'),
    ).toBeNull()
  })

  test('returns null when create reports domain_owned_by_different_organization', async () => {
    mockCloud(undefined, undefined, {
      createError: { type: 'domain_owned_by_different_organization' },
    })
    expect(
      await ensureApexDomainInOrganization('team1', 'api.example.com'),
    ).toBeNull()
  })

  test('isApexDomainInUse ignores lookalike domains without a label boundary', async () => {
    const { listRuleQueries } = mockCloud(undefined, undefined, {
      ruleDomains: ['notexample.com', 'api.notexample.com'],
    })
    expect(await isApexDomainInUse('proj1', 'fra', 'example.com')).toBe(false)
    expect(listRuleQueries).toHaveLength(1)
  })

  test('isApexDomainInUse matches the exact apex domain', async () => {
    mockCloud(undefined, undefined, {
      ruleDomains: ['example.com'],
    })
    expect(await isApexDomainInUse('proj1', 'fra', '  Example.COM  ')).toBe(
      true,
    )
  })

  test('isApexDomainInUse matches subdomains and nested subdomains', async () => {
    mockCloud(undefined, undefined, {
      ruleDomains: ['api.example.com'],
    })
    expect(await isApexDomainInUse('proj1', 'fra', 'example.com')).toBe(true)

    mockCloud(undefined, undefined, {
      ruleDomains: ['a.b.example.com'],
    })
    expect(await isApexDomainInUse('proj1', 'fra', 'example.com')).toBe(true)
  })

  test('isApexDomainInUse returns false without querying for a blank apex', async () => {
    const { listRuleQueries } = mockCloud(undefined, undefined, {
      ruleDomains: ['example.com'],
    })
    expect(await isApexDomainInUse('proj1', 'fra', '   ')).toBe(false)
    expect(listRuleQueries).toHaveLength(0)
  })
})

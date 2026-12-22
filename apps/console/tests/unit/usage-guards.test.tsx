import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  test,
} from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { cleanup, render, waitFor } from '@testing-library/react'
import { createElement } from 'react'
import { UsageGaugeDimension, type Models } from '@appwrite.io/console'
import { fetchProjectById } from '@/lib/project-settings'
import {
  fetchOrganizationPlan,
  fetchOrganizationProjects,
} from '@/lib/react-query/hooks/organizations'
import { runtimeLogsUsageQueryOptions } from '@/lib/react-query/hooks/runtime-logs'
import {
  useProjectRequestsBreakdowns,
  type RequestsBreakdownQueryEntry,
} from '@/lib/react-query/hooks/usage-events'
import { fetchProjectRequestsChartOverview } from '@/lib/usage/requests-events'
import {
  fetchLatestUsageGaugeValue,
  fetchUsageGaugeBreakdown,
} from '@/lib/usage/usage-gauges-common'
import { PREMIUM_GEO_REQUEST_DIMENSIONS } from '@/lib/usage/usage-filter-configs'
import { isUsageAddonNotFoundError } from '@/lib/usage/usage-history-errors'
import { premiumGeoState, type PremiumGeoState } from '@/lib/usage/premium-geo'

/**
 * The usage API refuses a paused project (403 `project_paused`) and a premium
 * geo breakdown for a project without the add-on (404 `addon_not_found`): about
 * 100,000 refused reads a week from the Console. These check it no longer
 * sends them.
 */

const sent: { url: URL; project: string | null }[] = []
const projects = new Map<string, string>()
const originalFetch = globalThis.fetch

function json(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { 'content-type': 'application/json' },
  })
}

function project($id: string): Partial<Models.Project> {
  return {
    $id,
    name: $id,
    teamId: 'org',
    region: 'fra',
    status: projects.get($id),
  }
}

beforeEach(() => {
  sent.length = 0
  globalThis.fetch = (async (input: unknown, init?: RequestInit) => {
    const url = new URL(String(input))
    const headers = new Headers(init?.headers)
    sent.push({ url, project: headers.get('x-appwrite-project') })
    if (url.pathname.endsWith('/organization/projects')) {
      return json({
        total: projects.size,
        projects: [...projects.keys()].map(project),
      })
    }
    if (url.pathname.endsWith('/project')) {
      return json(project(headers.get('x-appwrite-project') ?? ''))
    }
    return json({ total: 0, metrics: [] })
  }) as typeof fetch
})

afterEach(() => {
  globalThis.fetch = originalFetch
  projects.clear()
})

function usageReads() {
  return sent.filter(({ url }) => url.pathname.includes('/usage/'))
}

function requestedDimensions(): string[] {
  return usageReads().flatMap(({ url }) =>
    [...url.searchParams.entries()]
      .filter(([key]) => key.startsWith('dimensions'))
      .map(([, value]) => value),
  )
}

const lastDay = {
  from: new Date(Date.now() - 24 * 60 * 60 * 1000),
  to: new Date(),
}

describe('usage requests through the Console SDK', () => {
  test('requests a resource breakdown by descending value without a time interval', async () => {
    await fetchUsageGaugeBreakdown(
      'storage-app',
      'storage.files.bytes',
      lastDay.from,
      lastDay.to,
      [UsageGaugeDimension.ResourceId, UsageGaugeDimension.ResourceType],
      8,
    )

    const [{ url }] = usageReads()
    expect(url.pathname.endsWith('/usage/gauges')).toBe(true)
    expect(requestedDimensions()).toEqual(['resourceId', 'resourceType'])
    expect(url.searchParams.get('orderBy')).toBe('value')
    expect(url.searchParams.get('orderDir')).toBe('desc')
    expect(url.searchParams.get('limit')).toBe('8')
    expect(url.searchParams.has('interval')).toBe(false)
  })

  test('requests runtime log buckets in chronological order', async () => {
    await new QueryClient().fetchQuery(
      runtimeLogsUsageQueryOptions('log-chart', null, null, {
        range: '1h',
        stream: 'all',
      }),
    )

    const [{ url }] = usageReads()
    expect(url.pathname.endsWith('/usage/events')).toBe(true)
    expect(url.searchParams.get('interval')).toBe('1m')
    expect(url.searchParams.get('orderBy')).toBe('time')
    expect(url.searchParams.get('orderDir')).toBe('asc')
    expect(requestedDimensions()).toEqual([])
  })
})

describe('usage reads for a paused project', () => {
  test('are not sent once the project was read as paused', async () => {
    projects.set('paused-app', 'paused')
    await fetchProjectById('paused-app')

    await expect(
      fetchProjectRequestsChartOverview('paused-app', lastDay),
    ).rejects.toThrow('paused')
    await expect(
      fetchLatestUsageGaugeValue(
        'paused-app',
        'storage.files.bytes',
        lastDay.from,
        lastDay.to,
      ),
    ).rejects.toThrow('paused')

    expect(usageReads()).toEqual([])
  })

  test("are not sent for paused projects on the organization's project list", async () => {
    projects.set('listed-paused', 'paused')
    projects.set('listed-active', 'active')
    await fetchOrganizationProjects('org')

    await expect(
      fetchProjectRequestsChartOverview('listed-paused', lastDay),
    ).rejects.toThrow('paused')
    await fetchProjectRequestsChartOverview('listed-active', lastDay)

    expect(usageReads().length).toBeGreaterThan(0)
    expect(usageReads().map(({ project }) => project)).not.toContain(
      'listed-paused',
    )
  })

  test('are not sent for the runtime logs chart of a paused project', async () => {
    projects.set('paused-logs', 'paused')
    projects.set('active-logs', 'active')
    await fetchProjectById('paused-logs')
    await fetchProjectById('active-logs')
    const readChart = (projectId: string) =>
      new QueryClient().fetchQuery(
        runtimeLogsUsageQueryOptions(projectId, null, null, {
          range: '1h',
          stream: 'all',
        }),
      )

    await expect(readChart('paused-logs')).rejects.toThrow('paused')
    expect(usageReads()).toEqual([])

    await readChart('active-logs')
    expect(usageReads().map(({ project }) => project)).toEqual(['active-logs'])
  })

  test('are sent again once the project is read active after a resume', async () => {
    projects.set('resumed-app', 'paused')
    await fetchProjectById('resumed-app')
    projects.set('resumed-app', 'active')
    await fetchProjectById('resumed-app')

    await fetchProjectRequestsChartOverview('resumed-app', lastDay)

    expect(usageReads().length).toBeGreaterThan(0)
  })
})

describe('premium geo breakdowns', () => {
  beforeAll(() => {
    GlobalRegistrator.register()
  })

  afterAll(async () => {
    cleanup()
    await GlobalRegistrator.unregister()
  })

  async function renderBreakdowns(premiumGeo: PremiumGeoState) {
    let entries: RequestsBreakdownQueryEntry[] = []
    function Breakdowns() {
      entries = useProjectRequestsBreakdowns(
        'geo-app',
        lastDay,
        true,
        true,
        premiumGeo,
      )
      return null
    }
    render(
      createElement(
        QueryClientProvider,
        { client: new QueryClient() },
        createElement(Breakdowns),
      ),
    )
    // Every breakdown the hook asks for has answered
    await waitFor(() => expect(requestedDimensions()).toContain('country'))
    await waitFor(() =>
      expect(
        entries
          .filter(
            (entry) =>
              !PREMIUM_GEO_REQUEST_DIMENSIONS.has(entry.section.dimension),
          )
          .every((entry) => !entry.isLoading),
      ).toBe(true),
    )
    cleanup()
    return entries
  }

  function premiumEntries(entries: RequestsBreakdownQueryEntry[]) {
    return entries.filter((entry) =>
      PREMIUM_GEO_REQUEST_DIMENSIONS.has(entry.section.dimension),
    )
  }

  test('are not sent for a project without the add-on, and show its curtain', async () => {
    const entries = await renderBreakdowns('off')

    for (const dimension of PREMIUM_GEO_REQUEST_DIMENSIONS) {
      expect(requestedDimensions()).not.toContain(dimension)
    }
    const premium = premiumEntries(entries)
    expect(premium.length).toBe(PREMIUM_GEO_REQUEST_DIMENSIONS.size)
    for (const entry of premium) {
      expect(entry.isError).toBe(true)
      expect(isUsageAddonNotFoundError(entry.error)).toBe(true)
    }
  })

  test('wait while the add-ons are still loading', async () => {
    const entries = await renderBreakdowns('pending')

    for (const dimension of PREMIUM_GEO_REQUEST_DIMENSIONS) {
      expect(requestedDimensions()).not.toContain(dimension)
    }
    for (const entry of premiumEntries(entries)) {
      expect(entry.isLoading).toBe(true)
      expect(entry.isError).toBe(false)
    }
  })

  test('are sent for a project with the add-on', async () => {
    await renderBreakdowns('on')

    await waitFor(() => {
      for (const dimension of PREMIUM_GEO_REQUEST_DIMENSIONS) {
        expect(requestedDimensions()).toContain(dimension)
      }
    })
  })
})

describe('premiumGeoState', () => {
  function addon(
    key: string,
    overrides: Partial<Models.Addon> = {},
  ): Models.Addon {
    return {
      $id: key,
      $createdAt: '',
      $updatedAt: '',
      $permissions: [],
      key,
      resourceType: 'project',
      resourceId: 'geo-app',
      status: 'active',
      currentValue: 1,
      ...overrides,
    } as Models.Addon
  }
  const SELLS_BOTH = {
    supportedAddons: { premiumGeoDB: true, premiumGeoDBOrg: true },
  }
  const SELLS_NONE = {
    supportedAddons: { premiumGeoDB: false, premiumGeoDBOrg: false },
  }

  test('is off on a plan that sells neither add-on, without reading the add-ons', () => {
    expect(premiumGeoState(SELLS_NONE, undefined, undefined)).toBe('off')
  })

  test("is on with the project's or the organization's add-on on", () => {
    expect(premiumGeoState(SELLS_BOTH, [addon('premiumGeoDB')], [])).toBe('on')
    expect(premiumGeoState(SELLS_BOTH, [], [addon('premiumGeoDBOrg')])).toBe(
      'on',
    )
  })

  test('is off without an add-on that is on', () => {
    expect(premiumGeoState(SELLS_BOTH, [], [])).toBe('off')
    expect(
      premiumGeoState(
        SELLS_BOTH,
        [addon('premiumGeoDB', { status: 'pending' })],
        [],
      ),
    ).toBe('off')
    expect(
      premiumGeoState(
        SELLS_BOTH,
        [addon('premiumGeoDB', { currentValue: 0 })],
        [],
      ),
    ).toBe('off')
    // An add-on the plan no longer sells does not count, as in Cloud
    expect(premiumGeoState(SELLS_NONE, [addon('premiumGeoDB')], [])).toBe('off')
  })

  test('is pending until the plan and the add-ons are read', () => {
    expect(premiumGeoState(undefined, undefined, undefined)).toBe('pending')
    expect(premiumGeoState(SELLS_BOTH, [], undefined)).toBe('pending')
  })

  test('is on when an add-on list cannot be read, as before the check', () => {
    expect(premiumGeoState(SELLS_BOTH, [], null)).toBe('on')
  })

  test('is on when the plan cannot be read, as before the check', async () => {
    let planRequests = 0
    globalThis.fetch = (async () => {
      planRequests++
      return new Response('{}', { status: 503 })
    }) as unknown as typeof fetch

    // What a failed read answers, not a plan written for the test
    const plan = await fetchOrganizationPlan('org')

    expect(planRequests).toBe(1)
    expect(premiumGeoState(plan, undefined, undefined)).toBe('on')
  })
})

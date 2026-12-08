import {
  afterAll,
  afterEach,
  beforeAll,
  describe,
  expect,
  spyOn,
  test,
} from 'bun:test'
import { registerDom, unregisterDom } from './dom.ts'
import {
  QueryClient,
  QueryClientProvider,
  QueryObserver,
} from '@tanstack/react-query'
import type { QueryKey } from '@tanstack/react-query'
import { act, cleanup, renderHook } from '@testing-library/react'
import { createElement } from 'react'
import type { ReactNode } from 'react'
import {
  Distribution,
  DistributionBuildTransition,
  DistributionFramework,
  DistributionPlatform,
  DistributionProvider,
  DistributionSubmissionTransition,
  Query,
} from '@appwrite.io/console'
import type { Account, Models } from '@appwrite.io/console'
import type { MethodParams } from '@/lib/appwrite/sdk'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import {
  DISTRIBUTION_LOGS_PAGE_SIZE,
  allDistributionConnectionsQueryOptions,
  allDistributionSigningIdentitiesQueryOptions,
  distributionAppQueryOptions,
  distributionAppsQueryOptions,
  distributionArtifactsQueryOptions,
  distributionBuildLogsQueryOptions,
  distributionBuildQueryOptions,
  distributionBuildsQueryOptions,
  distributionCheckQueryOptions,
  distributionConnectionsQueryOptions,
  distributionLatestBuildQueryOptions,
  distributionListingQueryOptions,
  distributionListingsQueryOptions,
  distributionLatestSubmissionQueryOptions,
  distributionReleaseBuildsQueryOptions,
  distributionReleaseQueryOptions,
  distributionReleasesQueryOptions,
  distributionSigningIdentitiesQueryOptions,
  distributionSubmissionsQueryOptions,
  distributionTargetsQueryOptions,
  distributionVariablesQueryOptions,
  fetchDistributionBuildLogs,
  fetchDistributionLatestBuild,
  fetchNewerDistributionBuildLogs,
  useCreateDistributionApp,
  useCreateDistributionAppleConnection,
  useCreateDistributionBuild,
  useCreateDistributionCheck,
  useCreateDistributionIosSigningIdentity,
  useCreateDistributionListing,
  useCreateDistributionListingScreenshot,
  useCreateDistributionSubmission,
  useCreateDistributionTarget,
  useCreateDistributionVariable,
  useDeleteDistributionConnection,
  useDeleteDistributionListing,
  useDeleteDistributionListingScreenshot,
  useDeleteDistributionTarget,
  useDeleteDistributionVariable,
  useUpdateDistributionApp,
  useUpdateDistributionBuildStatus,
  useUpdateDistributionListing,
  useUpdateDistributionRelease,
  useUpdateDistributionSubmissionStatus,
  useUpdateDistributionTarget,
  useUpdateDistributionVariable,
} from '@/lib/react-query/hooks/distribution'

const PROJECT_ID = 'project'
const APP_ID = 'app'
const BUILD_ID = 'build'
const LISTING_ID = 'listing'

type ParsedQuery = { method: string; attribute?: string; values?: unknown[] }
type Params = Record<string, unknown>
type Call = { method: string; params: Params }
type Run = () => () => Promise<unknown>

let queryClient = new QueryClient()
const calls: Call[] = []
const spies: { mockRestore: () => void }[] = []
const unsubscribes: (() => void)[] = []

function serve(
  method: keyof Distribution,
  respond: (params: Params) => unknown = (params) => params,
): void {
  spies.push(
    spyOn(Distribution.prototype, method).mockImplementation((async (
      params: Params,
    ) => {
      calls.push({ method, params })
      return respond(params)
    }) as never),
  )
}

function parse(queries: unknown): ParsedQuery[] {
  return (queries as string[]).map((query) => JSON.parse(query) as ParsedQuery)
}

function request(index: number): Params {
  const { params } = calls[index]
  return { ...params, queries: parse(params.queries) }
}

function wrapper({ children }: { children: ReactNode }) {
  return createElement(QueryClientProvider, { client: queryClient }, children)
}

async function mutate(run: Run): Promise<void> {
  const { result } = renderHook(run, { wrapper })
  await act(async () => {
    await result.current()
    await new Promise((resolve) => setTimeout(resolve, 0))
  })
}

function seed(queryKey: QueryKey): void {
  queryClient.setQueryData(queryKey, { seeded: queryKey })
}

function observe(queryKey: QueryKey): () => number {
  let fetches = 0
  const observer = new QueryObserver(queryClient, {
    queryKey,
    queryFn: async () => {
      fetches++
      return { fetches }
    },
    staleTime: Infinity,
  })
  unsubscribes.push(observer.subscribe(() => {}))
  return () => fetches
}

function log(index: number): Models.DistributionLog {
  return {
    $id: `log${index}`,
    $createdAt: '',
    buildId: BUILD_ID,
    sequence: String(1000 - index),
    chunk: 0,
    stage: 'build',
    content: `line ${index}\n`,
  }
}

beforeAll(() => {
  registerDom()
})

afterEach(() => {
  for (const unsubscribe of unsubscribes.splice(0)) unsubscribe()
  for (const spy of spies.splice(0)) spy.mockRestore()
  calls.length = 0
  cleanup()
  queryClient.clear()
  queryClient = new QueryClient()
})

afterAll(async () => {
  await unregisterDom()
})

describe('distribution method params', () => {
  test('resolve to the object form of a generated method', () => {
    type IsNever<T> = [T] extends [never] ? true : false
    const listParamsResolve: IsNever<MethodParams<Distribution['listApps']>> =
      false
    const createParams: MethodParams<Distribution['createApp']> = {
      appId: 'app',
      name: 'App',
      framework: DistributionFramework.Flutter,
    }
    const literalParams: MethodParams<Distribution['createApp']> = {
      appId: 'app',
      name: 'App',
      // @ts-expect-error a framework is an SDK enum member, not a string literal
      framework: 'flutter',
    }
    // @ts-expect-error a method without arguments has no params object
    const noParams: MethodParams<Account['delete']> = {}

    expect(listParamsResolve).toBe(false)
    expect(createParams.framework).toBe(DistributionFramework.Flutter)
    expect(literalParams.appId).toBe('app')
    expect(noParams as object).toEqual({})
  })
})

describe('distribution query keys', () => {
  test.each<[string, QueryKey, unknown[]]>([
    [
      'apps',
      distributionAppsQueryOptions(PROJECT_ID, 0, DEFAULT_PAGE_SIZE, '')
        .queryKey,
      ['distribution-apps', PROJECT_ID, 0, DEFAULT_PAGE_SIZE, ''],
    ],
    [
      'an app',
      distributionAppQueryOptions(PROJECT_ID, APP_ID).queryKey,
      ['distribution-app', PROJECT_ID, APP_ID],
    ],
    [
      'targets',
      distributionTargetsQueryOptions(PROJECT_ID, APP_ID).queryKey,
      ['distribution-targets', PROJECT_ID, APP_ID],
    ],
    [
      'variables',
      distributionVariablesQueryOptions(PROJECT_ID, APP_ID).queryKey,
      ['distribution-variables', PROJECT_ID, APP_ID],
    ],
    [
      'connections',
      distributionConnectionsQueryOptions(PROJECT_ID, 0, DEFAULT_PAGE_SIZE, '')
        .queryKey,
      ['distribution-connections', PROJECT_ID, 0, DEFAULT_PAGE_SIZE, '', null],
    ],
    [
      'every connection of a provider',
      allDistributionConnectionsQueryOptions(
        PROJECT_ID,
        DistributionProvider.Apple,
      ).queryKey,
      ['distribution-connections', PROJECT_ID, 'all', 'apple'],
    ],
    [
      'signing identities',
      distributionSigningIdentitiesQueryOptions(
        PROJECT_ID,
        0,
        DEFAULT_PAGE_SIZE,
      ).queryKey,
      [
        'distribution-signing-identities',
        PROJECT_ID,
        0,
        DEFAULT_PAGE_SIZE,
        null,
      ],
    ],
    [
      'every signing identity of a platform',
      allDistributionSigningIdentitiesQueryOptions(
        PROJECT_ID,
        DistributionPlatform.Ios,
      ).queryKey,
      ['distribution-signing-identities', PROJECT_ID, 'all', 'ios'],
    ],
    [
      'builds',
      distributionBuildsQueryOptions(PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE)
        .queryKey,
      ['distribution-builds', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, null],
    ],
    [
      'a build',
      distributionBuildQueryOptions(PROJECT_ID, APP_ID, BUILD_ID).queryKey,
      ['distribution-build', PROJECT_ID, APP_ID, BUILD_ID],
    ],
    [
      'the latest build of a target',
      distributionLatestBuildQueryOptions(PROJECT_ID, APP_ID, 'target')
        .queryKey,
      ['distribution-builds', PROJECT_ID, APP_ID, 'latest', 'target'],
    ],
    [
      'the builds of a release',
      distributionReleaseBuildsQueryOptions(PROJECT_ID, APP_ID, 'release')
        .queryKey,
      ['distribution-builds', PROJECT_ID, APP_ID, 'release', 'release'],
    ],
    [
      'build logs',
      distributionBuildLogsQueryOptions(PROJECT_ID, APP_ID, BUILD_ID).queryKey,
      ['distribution-build-logs', PROJECT_ID, APP_ID, BUILD_ID],
    ],
    [
      'artifacts',
      distributionArtifactsQueryOptions(
        PROJECT_ID,
        APP_ID,
        0,
        DEFAULT_PAGE_SIZE,
      ).queryKey,
      [
        'distribution-artifacts',
        PROJECT_ID,
        APP_ID,
        0,
        DEFAULT_PAGE_SIZE,
        null,
      ],
    ],
    [
      'releases',
      distributionReleasesQueryOptions(
        PROJECT_ID,
        APP_ID,
        0,
        DEFAULT_PAGE_SIZE,
        '',
      ).queryKey,
      ['distribution-releases', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, ''],
    ],
    [
      'a release',
      distributionReleaseQueryOptions(PROJECT_ID, APP_ID, 'release').queryKey,
      ['distribution-release', PROJECT_ID, APP_ID, 'release'],
    ],
    [
      'the submissions of a release',
      distributionSubmissionsQueryOptions(PROJECT_ID, APP_ID, 'release')
        .queryKey,
      ['distribution-submissions', PROJECT_ID, APP_ID, 'release', 'release'],
    ],
    [
      'the latest submission of a target',
      distributionLatestSubmissionQueryOptions(PROJECT_ID, APP_ID, 'target')
        .queryKey,
      ['distribution-submissions', PROJECT_ID, APP_ID, 'latest', 'target'],
    ],
    [
      'a check without a track',
      distributionCheckQueryOptions(PROJECT_ID, APP_ID, 'target').queryKey,
      ['distribution-check', PROJECT_ID, APP_ID, 'target', null],
    ],
    [
      'a check on a track',
      distributionCheckQueryOptions(PROJECT_ID, APP_ID, 'target', 'beta')
        .queryKey,
      ['distribution-check', PROJECT_ID, APP_ID, 'target', 'beta'],
    ],
    [
      'listings',
      distributionListingsQueryOptions(PROJECT_ID, APP_ID, 2, 10).queryKey,
      ['distribution-listings', PROJECT_ID, APP_ID, 2, 10],
    ],
    [
      'a listing',
      distributionListingQueryOptions(PROJECT_ID, APP_ID, LISTING_ID).queryKey,
      ['distribution-listing', PROJECT_ID, APP_ID, LISTING_ID],
    ],
  ])('keys %s as the route loaders prefetch it', (_, queryKey, expected) => {
    expect([...queryKey]).toEqual(expected)
  })

  test('listing queries stay idle without an app or a listing', () => {
    expect(distributionListingsQueryOptions(PROJECT_ID, null).enabled).toBe(
      false,
    )
    expect(
      distributionListingQueryOptions(PROJECT_ID, APP_ID, '').enabled,
    ).toBe(false)
  })
})

describe('distribution search', () => {
  test.each<[string, keyof Distribution, (search: string) => unknown]>([
    [
      'apps',
      'listApps',
      (search) =>
        queryClient.fetchQuery(
          distributionAppsQueryOptions(
            PROJECT_ID,
            0,
            DEFAULT_PAGE_SIZE,
            search,
          ),
        ),
    ],
    [
      'connections',
      'listConnections',
      (search) =>
        queryClient.fetchQuery(
          distributionConnectionsQueryOptions(
            PROJECT_ID,
            0,
            DEFAULT_PAGE_SIZE,
            search,
          ),
        ),
    ],
    [
      'releases',
      'listReleases',
      (search) =>
        queryClient.fetchQuery(
          distributionReleasesQueryOptions(
            PROJECT_ID,
            APP_ID,
            0,
            DEFAULT_PAGE_SIZE,
            search,
          ),
        ),
    ],
  ])('sends a search for %s inside its queries', async (_, method, fetch) => {
    serve(method, () => ({ total: 0 }))

    await fetch('  shop  ')
    await fetch('   ')

    const [searched, blank] = calls
    expect(Object.keys(searched.params)).not.toContain('search')
    expect(searched.params.queries).toContain(Query.search('search', 'shop'))
    expect(
      parse(blank.params.queries).map((query) => query.method),
    ).not.toContain('search')
  })
})

describe('distribution mutations', () => {
  test.each<[string, keyof Distribution, (params: Params) => unknown, Run]>([
    [
      'creating an app caches it',
      'createApp',
      (params) => ({ $id: params.appId, ...params }),
      () => {
        const create = useCreateDistributionApp(PROJECT_ID)
        return () =>
          create.mutateAsync({
            name: 'Shop',
            framework: DistributionFramework.Flutter,
          })
      },
    ],
    [
      'updating an app caches it',
      'updateApp',
      (params) => ({ $id: params.appId, ...params }),
      () => {
        const update = useUpdateDistributionApp(PROJECT_ID)
        return () => update.mutateAsync({ appId: APP_ID, name: 'Shop' })
      },
    ],
  ])('%s and refreshes the app lists', async (_, method, respond, run) => {
    serve(method, respond)
    seed(['distribution-apps', PROJECT_ID, 0, DEFAULT_PAGE_SIZE, ''])
    seed(['distribution-apps', 'other', 0, DEFAULT_PAGE_SIZE, ''])

    await mutate(run)

    const [{ params }] = calls
    expect(typeof params.appId).toBe('string')
    expect(
      queryClient.getQueryData<unknown>([
        'distribution-app',
        PROJECT_ID,
        params.appId,
      ]),
    ).toEqual({ $id: params.appId, ...params })
    expect(
      queryClient.getQueryData<unknown>([
        'distribution-apps',
        PROJECT_ID,
        0,
        DEFAULT_PAGE_SIZE,
        '',
      ]),
    ).toBeUndefined()
    expect(
      queryClient.getQueryData<unknown>([
        'distribution-apps',
        'other',
        0,
        DEFAULT_PAGE_SIZE,
        '',
      ]),
    ).toBeDefined()
  })

  test.each<
    [string, keyof Distribution, (params: Params) => unknown, Run, QueryKey[]]
  >([
    [
      'creating a target',
      'createTarget',
      (params) => ({ $id: params.targetId, ...params }),
      () => {
        const create = useCreateDistributionTarget(PROJECT_ID)
        return () =>
          create.mutateAsync({
            appId: APP_ID,
            platform: DistributionPlatform.Ios,
            identifier: 'io.acme.shop',
          })
      },
      [['distribution-targets', PROJECT_ID, APP_ID]],
    ],
    [
      'deleting a target',
      'deleteTarget',
      () => ({}),
      () => {
        const remove = useDeleteDistributionTarget(PROJECT_ID)
        return () => remove.mutateAsync({ appId: APP_ID, targetId: 'target' })
      },
      [['distribution-targets', PROJECT_ID, APP_ID]],
    ],
    [
      'creating a variable',
      'createVariable',
      (params) => ({ $id: params.variableId, ...params }),
      () => {
        const create = useCreateDistributionVariable(PROJECT_ID, APP_ID)
        return () => create.mutateAsync({ key: ' API_TOKEN ', value: 'token' })
      },
      [['distribution-variables', PROJECT_ID, APP_ID]],
    ],
    [
      'updating a variable',
      'updateVariable',
      (params) => ({ $id: params.variableId, ...params }),
      () => {
        const update = useUpdateDistributionVariable(PROJECT_ID, APP_ID)
        return () =>
          update.mutateAsync({
            variableId: 'variable',
            key: 'API_TOKEN',
            value: 'rotated',
          })
      },
      [['distribution-variables', PROJECT_ID, APP_ID]],
    ],
    [
      'deleting a variable',
      'deleteVariable',
      () => ({}),
      () => {
        const remove = useDeleteDistributionVariable(PROJECT_ID, APP_ID)
        return () => remove.mutateAsync('variable')
      },
      [['distribution-variables', PROJECT_ID, APP_ID]],
    ],
    [
      'creating an Apple connection',
      'createAppleConnection',
      (params) => ({ $id: params.connectionId, ...params }),
      () => {
        const create = useCreateDistributionAppleConnection(PROJECT_ID)
        return () =>
          create.mutateAsync({
            name: 'Acme',
            keyId: 'KEY',
            issuerId: 'issuer',
            privateKey: 'key',
          })
      },
      [
        [
          'distribution-connections',
          PROJECT_ID,
          0,
          DEFAULT_PAGE_SIZE,
          '',
          null,
        ],
        ['distribution-connections', PROJECT_ID, 'all', 'apple'],
      ],
    ],
    [
      'deleting a connection',
      'deleteConnection',
      () => ({}),
      () => {
        const remove = useDeleteDistributionConnection(PROJECT_ID)
        return () => remove.mutateAsync('connection')
      },
      [['distribution-connections', PROJECT_ID, 'all', 'google']],
    ],
    [
      'creating an iOS signing identity',
      'createIosSigningIdentity',
      (params) => ({ $id: params.signingIdentityId, ...params }),
      () => {
        const create = useCreateDistributionIosSigningIdentity(PROJECT_ID)
        return () => create.mutateAsync({ name: 'Distribution' })
      },
      [
        ['distribution-signing-identities', PROJECT_ID, 'all', 'ios'],
        [
          'distribution-signing-identities',
          PROJECT_ID,
          0,
          DEFAULT_PAGE_SIZE,
          null,
        ],
      ],
    ],
    [
      'updating a release',
      'updateRelease',
      (params) => ({ $id: params.releaseId, ...params }),
      () => {
        const update = useUpdateDistributionRelease(PROJECT_ID)
        return () =>
          update.mutateAsync({
            appId: APP_ID,
            releaseId: 'release',
            version: '2.0.0',
          })
      },
      [
        ['distribution-releases', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, ''],
        ['distribution-releases', PROJECT_ID, APP_ID, 'open'],
      ],
    ],
    [
      'creating a build',
      'createBuild',
      (params) => ({ $id: BUILD_ID, ...params }),
      () => {
        const create = useCreateDistributionBuild(PROJECT_ID)
        return () => create.mutateAsync({ appId: APP_ID, targetId: 'target' })
      },
      [
        ['distribution-builds', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, null],
        ['distribution-builds', PROJECT_ID, APP_ID, 'latest', 'target'],
        ['distribution-app', PROJECT_ID, APP_ID],
      ],
    ],
    [
      'cancelling a build',
      'updateBuildStatus',
      (params) => ({ $id: params.buildId, ...params }),
      () => {
        const update = useUpdateDistributionBuildStatus(PROJECT_ID)
        return () =>
          update.mutateAsync({
            appId: APP_ID,
            buildId: BUILD_ID,
            status: DistributionBuildTransition.Canceled,
          })
      },
      [
        ['distribution-builds', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, null],
        ['distribution-app', PROJECT_ID, APP_ID],
      ],
    ],
    [
      'creating a submission',
      'createSubmission',
      (params) => ({ $id: 'submission', ...params }),
      () => {
        const create = useCreateDistributionSubmission(PROJECT_ID)
        return () =>
          create.mutateAsync({
            appId: APP_ID,
            releaseId: 'release',
            targetId: 'target',
            artifactId: 'artifact',
          })
      },
      [
        ['distribution-submissions', PROJECT_ID, APP_ID, 'release', 'release'],
        ['distribution-submissions', PROJECT_ID, APP_ID, 'latest', 'target'],
        ['distribution-release', PROJECT_ID, APP_ID, 'release'],
        ['distribution-releases', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE, ''],
      ],
    ],
    [
      'halting a submission',
      'updateSubmissionStatus',
      (params) => ({
        $id: params.submissionId,
        releaseId: 'release',
        ...params,
      }),
      () => {
        const update = useUpdateDistributionSubmissionStatus(PROJECT_ID)
        return () =>
          update.mutateAsync({
            appId: APP_ID,
            submissionId: 'submission',
            status: DistributionSubmissionTransition.Halted,
          })
      },
      [
        ['distribution-submissions', PROJECT_ID, APP_ID, 'release', 'release'],
        ['distribution-release', PROJECT_ID, APP_ID, 'release'],
        ['distribution-releases', PROJECT_ID, APP_ID, 'open'],
      ],
    ],
    [
      'deleting a listing',
      'deleteListing',
      () => ({}),
      () => {
        const remove = useDeleteDistributionListing(PROJECT_ID)
        return () =>
          remove.mutateAsync({ appId: APP_ID, listingId: LISTING_ID })
      },
      [
        ['distribution-listing', PROJECT_ID, APP_ID, LISTING_ID],
        ['distribution-listings', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE],
        ['distribution-check', PROJECT_ID, APP_ID, 'target', null],
      ],
    ],
    [
      'deleting a screenshot',
      'deleteListingScreenshot',
      () => ({}),
      () => {
        const remove = useDeleteDistributionListingScreenshot(PROJECT_ID)
        return () =>
          remove.mutateAsync({
            appId: APP_ID,
            listingId: LISTING_ID,
            screenshotId: 'screenshot',
          })
      },
      [
        ['distribution-listing', PROJECT_ID, APP_ID, LISTING_ID],
        ['distribution-listings', PROJECT_ID, APP_ID, 0, DEFAULT_PAGE_SIZE],
        ['distribution-check', PROJECT_ID, APP_ID, 'target', 'beta'],
      ],
    ],
  ])('%s refreshes what it changed', async (_, method, respond, run, keys) => {
    serve(method, respond)
    for (const queryKey of keys) seed(queryKey)
    const unrelated = ['distribution-targets', PROJECT_ID, 'other']
    seed(unrelated)

    await mutate(run)

    expect(calls.map((call) => call.method)).toEqual([method])
    for (const queryKey of keys) {
      expect(queryClient.getQueryData<unknown>(queryKey)).toBeUndefined()
    }
    expect(queryClient.getQueryData<unknown>(unrelated)).toBeDefined()
  })

  test('refetches the targets on screen after updating one', async () => {
    serve('updateTarget', (params) => ({ $id: params.targetId, ...params }))
    const fetches = observe(['distribution-targets', PROJECT_ID, APP_ID])
    const otherFetches = observe(['distribution-targets', PROJECT_ID, 'other'])
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })

    await mutate(() => {
      const update = useUpdateDistributionTarget(PROJECT_ID)
      return () =>
        update.mutateAsync({
          appId: APP_ID,
          targetId: 'target',
          track: 'beta',
        })
    })

    expect(calls[0].params).toEqual({
      appId: APP_ID,
      targetId: 'target',
      track: 'beta',
    })
    expect(fetches()).toBe(2)
    expect(otherFetches()).toBe(1)
  })

  test('trims a variable key', async () => {
    serve('createVariable')

    await mutate(() => {
      const create = useCreateDistributionVariable(PROJECT_ID, APP_ID)
      return () => create.mutateAsync({ key: ' API_TOKEN ', value: 'token' })
    })

    const [{ params }] = calls
    expect(params).toMatchObject({
      appId: APP_ID,
      key: 'API_TOKEN',
      value: 'token',
    })
    expect(typeof params.variableId).toBe('string')
  })

  test('caches the build it created and the submission it halted', async () => {
    serve('createBuild', (params) => ({ $id: BUILD_ID, ...params }))
    serve('updateSubmissionStatus', (params) => ({
      $id: params.submissionId,
      releaseId: 'release',
      status: 'halted',
    }))

    await mutate(() => {
      const create = useCreateDistributionBuild(PROJECT_ID)
      return () => create.mutateAsync({ appId: APP_ID, targetId: 'target' })
    })
    await mutate(() => {
      const update = useUpdateDistributionSubmissionStatus(PROJECT_ID)
      return () =>
        update.mutateAsync({
          appId: APP_ID,
          submissionId: 'submission',
          status: DistributionSubmissionTransition.Halted,
        })
    })

    expect(
      queryClient.getQueryData<unknown>([
        'distribution-build',
        PROJECT_ID,
        APP_ID,
        BUILD_ID,
      ]),
    ).toEqual({ $id: BUILD_ID, appId: APP_ID, targetId: 'target' })
    expect(
      queryClient.getQueryData<unknown>([
        'distribution-submission',
        PROJECT_ID,
        APP_ID,
        'submission',
      ]),
    ).toEqual({ $id: 'submission', releaseId: 'release', status: 'halted' })
  })

  test('caches a check without a track under null', async () => {
    const check = { ready: true, issues: [] }
    serve('createCheck', () => check)

    await mutate(() => {
      const create = useCreateDistributionCheck(PROJECT_ID)
      return () => create.mutateAsync({ appId: APP_ID, targetId: 'target' })
    })

    expect(
      queryClient.getQueryData<unknown>([
        'distribution-check',
        PROJECT_ID,
        APP_ID,
        'target',
        null,
      ]),
    ).toEqual(check)
  })
})

describe('distribution listing mutations', () => {
  const listKey = [
    'distribution-listings',
    PROJECT_ID,
    APP_ID,
    0,
    DEFAULT_PAGE_SIZE,
  ]
  const checkKey = ['distribution-check', PROJECT_ID, APP_ID, 'target', null]
  const detailKey = ['distribution-listing', PROJECT_ID, APP_ID, LISTING_ID]

  function listing(params: Params): Params {
    return { $id: params.listingId, appId: params.appId, locale: 'en-US' }
  }

  test.each<[string, keyof Distribution, Run]>([
    [
      'creating a listing',
      'createListing',
      () => {
        const create = useCreateDistributionListing(PROJECT_ID)
        return () =>
          create.mutateAsync({
            appId: APP_ID,
            platform: DistributionPlatform.Ios,
            locale: 'en-US',
          })
      },
    ],
    [
      'updating a listing',
      'updateListing',
      () => {
        const update = useUpdateDistributionListing(PROJECT_ID)
        return () =>
          update.mutateAsync({
            appId: APP_ID,
            listingId: LISTING_ID,
            fields: { name: 'Shop' },
          })
      },
    ],
    [
      'adding a screenshot',
      'createListingScreenshot',
      () => {
        const create = useCreateDistributionListingScreenshot(PROJECT_ID)
        return () =>
          create.mutateAsync({
            appId: APP_ID,
            listingId: LISTING_ID,
            file: new File(['image'], 'screen.png', { type: 'image/png' }),
            set: 'iphone67',
          })
      },
    ],
  ])(
    '%s caches the listing and refreshes the listings and checks',
    async (_, method, run) => {
      serve(method, listing)
      seed(listKey)
      seed(checkKey)
      const unrelated = ['distribution-check', PROJECT_ID, 'other']
      seed(unrelated)

      await mutate(run)

      const [{ params }] = calls
      expect(typeof params.listingId).toBe('string')
      expect(
        queryClient.getQueryData<unknown>([
          'distribution-listing',
          PROJECT_ID,
          APP_ID,
          params.listingId,
        ]),
      ).toEqual(listing(params))
      expect(queryClient.getQueryData<unknown>(listKey)).toBeUndefined()
      expect(queryClient.getQueryData<unknown>(checkKey)).toBeUndefined()
      expect(queryClient.getQueryData<unknown>(unrelated)).toBeDefined()
    },
  )

  test('generates the id of a new screenshot', async () => {
    serve('createListingScreenshot', listing)

    await mutate(() => {
      const create = useCreateDistributionListingScreenshot(PROJECT_ID)
      return () =>
        create.mutateAsync({
          appId: APP_ID,
          listingId: LISTING_ID,
          file: new File(['image'], 'screen.png', { type: 'image/png' }),
          set: 'iphone67',
        })
    })

    const [{ params }] = calls
    expect(params.listingId).toBe(LISTING_ID)
    expect(typeof params.screenshotId).toBe('string')
  })

  test('refetches the listing, listings and checks on screen after deleting a screenshot', async () => {
    serve('deleteListingScreenshot', () => ({}))
    const detailFetches = observe(detailKey)
    const listFetches = observe(listKey)
    const checkFetches = observe(checkKey)
    const otherFetches = observe(['distribution-check', PROJECT_ID, 'other'])
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })

    await mutate(() => {
      const remove = useDeleteDistributionListingScreenshot(PROJECT_ID)
      return () =>
        remove.mutateAsync({
          appId: APP_ID,
          listingId: LISTING_ID,
          screenshotId: 'screenshot',
        })
    })

    expect(detailFetches()).toBe(2)
    expect(listFetches()).toBe(2)
    expect(checkFetches()).toBe(2)
    expect(otherFetches()).toBe(1)
  })

  test('forgets a deleted listing once nothing shows it', async () => {
    serve('deleteListing', () => ({}))
    observe(detailKey)
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })

    await mutate(() => {
      const remove = useDeleteDistributionListing(PROJECT_ID)
      return () => remove.mutateAsync({ appId: APP_ID, listingId: LISTING_ID })
    })

    expect(queryClient.getQueryData<unknown>(detailKey)).toBeDefined()
    for (const unsubscribe of unsubscribes.splice(0)) unsubscribe()
    expect(queryClient.getQueryData<unknown>(detailKey)).toBeUndefined()
  })
})

describe('distribution build logs', () => {
  function serveLogs(stored: Models.DistributionLog[]) {
    serve('listBuildLogs', ({ queries }) => {
      const cursor = parse(queries).find(
        (query) => query.method === 'cursorAfter',
      )?.values?.[0]
      const start = cursor
        ? stored.findIndex((item) => item.$id === cursor) + 1
        : 0
      return {
        total: 0,
        logs: stored.slice(start, start + DISTRIBUTION_LOGS_PAGE_SIZE),
      }
    })
  }

  test('pages newest first and points the cursor at the oldest fetched log', async () => {
    serveLogs(Array.from({ length: 150 }, (_, index) => log(index)))

    const first = await fetchDistributionBuildLogs(PROJECT_ID, APP_ID, BUILD_ID)
    const second = await fetchDistributionBuildLogs(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
      first.cursor,
    )

    expect(first.logs).toHaveLength(DISTRIBUTION_LOGS_PAGE_SIZE)
    expect(first.more).toBe(true)
    expect(first.cursor).toBe('log99')
    expect(second.logs).toHaveLength(50)
    expect(second.more).toBe(false)
    expect(second.cursor).toBe('log149')
    expect(request(0)).toEqual({
      appId: APP_ID,
      buildId: BUILD_ID,
      queries: [
        { method: 'orderDesc', attribute: 'sequence' },
        { method: 'orderDesc', attribute: 'chunk' },
        { method: 'limit', values: [DISTRIBUTION_LOGS_PAGE_SIZE] },
      ],
      total: false,
    })
    expect(parse(calls[1].params.queries).at(-1)).toEqual({
      method: 'cursorAfter',
      values: ['log99'],
    })
  })

  test('stops paging once a page comes back short', async () => {
    serveLogs([log(0)])

    await queryClient.fetchInfiniteQuery(
      distributionBuildLogsQueryOptions(PROJECT_ID, APP_ID, BUILD_ID),
    )
    const options = distributionBuildLogsQueryOptions(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
    )
    const data = queryClient.getQueryData(options.queryKey)

    expect(data?.pages[0]).toEqual({
      logs: [log(0)],
      more: false,
      cursor: 'log0',
      newest: 'log0',
    })
    expect(
      options.getNextPageParam(data!.pages[0], data!.pages, null, [null]),
    ).toBeUndefined()
  })

  test('returns no page cursor for a build without logs', async () => {
    serveLogs([])

    const page = await fetchDistributionBuildLogs(PROJECT_ID, APP_ID, BUILD_ID)

    expect(page).toEqual({ logs: [], more: false, cursor: null, newest: null })
  })

  test('anchors the newest page at its first fetched log', async () => {
    serveLogs(Array.from({ length: 150 }, (_, index) => log(index)))

    const first = await fetchDistributionBuildLogs(PROJECT_ID, APP_ID, BUILD_ID)

    expect(first.newest).toBe('log0')
  })

  test('fetches every log newer than the anchor across pages', async () => {
    serveLogs(Array.from({ length: 300 }, (_, index) => log(index)))

    const page = await fetchNewerDistributionBuildLogs(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
      'log180',
      new Set(),
    )

    expect(page.logs.map((row) => row.$id)).toEqual(
      Array.from({ length: 180 }, (_, index) => `log${index}`),
    )
    expect(page.newest).toBe('log0')
    expect(calls).toHaveLength(2)
  })

  test('stops at the anchor on the first page', async () => {
    serveLogs(Array.from({ length: 300 }, (_, index) => log(index)))

    const page = await fetchNewerDistributionBuildLogs(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
      'log0',
      new Set(),
    )

    expect(page.logs).toEqual([])
    expect(page.newest).toBeNull()
    expect(calls).toHaveLength(1)
  })

  test('without an anchor fetches until every known log is seen', async () => {
    serveLogs(Array.from({ length: 300 }, (_, index) => log(index)))

    const page = await fetchNewerDistributionBuildLogs(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
      null,
      new Set(['log3', 'log120']),
    )

    expect(page.logs).toHaveLength(200)
    expect(page.more).toBe(true)
    expect(page.cursor).toBe('log199')
    expect(calls).toHaveLength(2)
  })

  test('without an anchor or known logs fetches one page', async () => {
    serveLogs(Array.from({ length: 300 }, (_, index) => log(index)))

    const page = await fetchNewerDistributionBuildLogs(
      PROJECT_ID,
      APP_ID,
      BUILD_ID,
      null,
      new Set(),
    )

    expect(page.logs).toHaveLength(DISTRIBUTION_LOGS_PAGE_SIZE)
    expect(calls).toHaveLength(1)
  })
})

describe('distribution latest build', () => {
  test('asks for one build of the target without a total', async () => {
    const build = { $id: BUILD_ID } as Models.DistributionBuild
    serve('listBuilds', () => ({ total: 0, builds: [build] }))

    expect(
      await fetchDistributionLatestBuild(PROJECT_ID, APP_ID, 'target'),
    ).toBe(build)
    expect(request(0)).toEqual({
      appId: APP_ID,
      queries: [
        { method: 'equal', attribute: 'targetId', values: ['target'] },
        { method: 'orderDesc', attribute: '$createdAt' },
        { method: 'limit', values: [1] },
      ],
      total: false,
    })
  })
})

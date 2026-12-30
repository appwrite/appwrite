/**
 * React Query hooks for Errors: issues, their events and tags, usage and releases.
 */

import {
  infiniteQueryOptions,
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueryClient,
} from '@tanstack/react-query'
import {
  ID,
  Query,
  type ErrorIssueStatus,
  type ErrorReleaseStatus,
  type ErrorUsageInterval,
  type ErrorUsagePeriod,
  type Models,
} from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  buildFilterQueryString,
  mapToQueryParam,
  parseSort,
  queryParamToMap,
  type ListSearch,
} from '@/lib/table-filters'
import { DEFAULT_STALE_TIME, ERRORS_DEFAULT_PAGE_SIZE } from './constants'
import { nextCursorAfter } from './cursor'

export const ISSUE_SORTS = [
  'lastSeen',
  'firstSeen',
  'count',
  'userCount',
] as const
export type IssueSort = (typeof ISSUE_SORTS)[number]

export type ErrorsPeriod = '24h' | '7d' | '30d'

export type IssueListFilter = {
  search?: string
  /** Query strings from the filters popover, without the environment filter. */
  queries?: string[]
  /** Sent as its own parameter: the API resolves it from the event rollup. */
  environment?: string
  sort: IssueSort
  order: 'asc' | 'desc'
}

/** The list opens on unresolved issues; ignored and muted ones are a status filter away. */
export const ISSUES_DEFAULT_QUERY = mapToQueryParam(
  new Map([
    [
      { c: 'status', o: 'equal', v: 'unresolved' },
      buildFilterQueryString('equal', 'status', 'unresolved'),
    ],
  ]),
)
/** An explicit empty list in the link, so clearing the filters does not bring the default back. */
export const ISSUES_NO_FILTERS_QUERY = encodeURIComponent('[]')

/** The list's filter from its link, so the loader and the page read the same query. */
export function issueListFilter(search: ListSearch): IssueListFilter {
  let environment: string | undefined
  const queries: string[] = []
  for (const [key, query] of queryParamToMap(
    search.query ?? ISSUES_DEFAULT_QUERY,
  )) {
    if (key.c === 'environment') environment = String(key.v ?? '')
    else queries.push(query)
  }
  const sort = parseSort(search.sort)
  return {
    search: search.search?.trim() || undefined,
    queries: queries.length > 0 ? queries : undefined,
    environment: environment || undefined,
    sort: ISSUE_SORTS.find((field) => field === sort?.sortBy) ?? 'lastSeen',
    order: sort?.sortOrder ?? 'desc',
  }
}

/** Newest-seen first by default, a cursor page at a time. */
export function issuesInfiniteQueryOptions(
  projectId: string | null | undefined,
  filter: IssueListFilter,
) {
  return infiniteQueryOptions({
    queryKey: ['errors', 'issues', projectId, filter],
    queryFn: async ({ pageParam }) => {
      const queries = [
        ...(filter.queries ?? []),
        filter.order === 'asc'
          ? Query.orderAsc(filter.sort)
          : Query.orderDesc(filter.sort),
        Query.limit(ERRORS_DEFAULT_PAGE_SIZE),
      ]
      if (filter.search) queries.push(Query.search('search', filter.search))
      if (pageParam) queries.push(Query.cursorAfter(pageParam))
      // Counted once, with the first page.
      return await sdk.forProject(projectId!).errors.listIssues({
        queries,
        environment: filter.environment,
        total: !pageParam,
      })
    },
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (lastPage) =>
      nextCursorAfter(lastPage.issues, ERRORS_DEFAULT_PAGE_SIZE),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    placeholderData: keepPreviousData,
  })
}

export async function fetchIssue(projectId: string, issueId: string) {
  return await sdk.forProject(projectId).errors.getIssue({ issueId })
}

export function issueQueryOptions(
  projectId: string | null | undefined,
  issueId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['errors', 'issue', projectId, issueId],
    queryFn: () => fetchIssue(projectId!, issueId!),
    enabled: !!projectId && !!issueId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
  })
}

/** Newest first; the API pages events by offset only. */
export function issueEventsQueryOptions(
  projectId: string | null | undefined,
  issueId: string | null | undefined,
  page: number = 0,
  limit: number = ERRORS_DEFAULT_PAGE_SIZE,
) {
  return queryOptions({
    queryKey: ['errors', 'events', projectId, issueId, page, limit],
    queryFn: () =>
      sdk.forProject(projectId!).errors.listIssueEvents({
        issueId: issueId!,
        queries: [Query.limit(limit), Query.offset(page * limit)],
      }),
    enabled: !!projectId && !!issueId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    placeholderData: keepPreviousData,
  })
}

export function issueEventQueryOptions(
  projectId: string | null | undefined,
  issueId: string | null | undefined,
  eventId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['errors', 'event', projectId, issueId, eventId],
    queryFn: () =>
      sdk
        .forProject(projectId!)
        .errors.getIssueEvent({ issueId: issueId!, eventId: eventId! }),
    enabled: !!projectId && !!issueId && !!eventId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

export function issueTagsQueryOptions(
  projectId: string | null | undefined,
  issueId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['errors', 'tags', projectId, issueId],
    queryFn: () =>
      sdk.forProject(projectId!).errors.listIssueTags({ issueId: issueId! }),
    enabled: !!projectId && !!issueId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
  })
}

/** How a tag's values are spread over the issue's events. */
export function issueTagQueryOptions(
  projectId: string | null | undefined,
  issueId: string | null | undefined,
  key: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['errors', 'tag', projectId, issueId, key],
    queryFn: () =>
      sdk
        .forProject(projectId!)
        .errors.getIssueTag({ issueId: issueId!, key: key! }),
    enabled: !!projectId && !!issueId && !!key,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    placeholderData: keepPreviousData,
  })
}

/** Events per hour over a day, per day over longer periods; one issue's when `issueId` is set. */
export function errorsUsageQueryOptions(
  projectId: string | null | undefined,
  period: ErrorsPeriod,
  issueId?: string,
) {
  return queryOptions({
    queryKey: ['errors', 'usage', projectId, issueId ?? null, period],
    queryFn: () =>
      sdk.forProject(projectId!).errors.getUsage({
        issueId,
        period: period as ErrorUsagePeriod,
        interval: (period === '24h' ? '1h' : '1d') as ErrorUsageInterval,
      }),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    placeholderData: keepPreviousData,
  })
}

export type IssueChanges = {
  status?: Models.ErrorIssue['status']
  resolvedInRelease?: string
  ignoreUntil?: string
  ignoreCount?: number
  assigneeId?: string
  notes?: string
}

/** Sends only the fields passed in `changes`. */
export function useUpdateIssue(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({
      issueId,
      changes,
    }: {
      issueId: string
      changes: IssueChanges
    }) =>
      sdk.forProject(projectId).errors.updateIssue({
        issueId,
        ...changes,
        status: changes.status as ErrorIssueStatus | undefined,
      }),
    onSuccess: async (issue) => {
      queryClient.setQueryData(
        issueQueryOptions(projectId, issue.$id).queryKey,
        issue,
      )
      await queryClient.refetchQueries({
        queryKey: ['errors', 'issues', projectId],
      })
    },
  })
}

export function useDeleteIssue(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async (issueId: string) => {
      await sdk.forProject(projectId).errors.deleteIssue({ issueId })
      return issueId
    },
    onSuccess: async (issueId) => {
      await queryClient.refetchQueries({
        queryKey: ['errors', 'issues', projectId],
      })
      queryClient.removeQueries({
        queryKey: issueQueryOptions(projectId, issueId).queryKey,
      })
    },
  })
}

/** Newest release first, the API's default order. */
export function releasesQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = ERRORS_DEFAULT_PAGE_SIZE,
) {
  return queryOptions({
    queryKey: ['errors', 'releases', projectId, page, limit],
    queryFn: () =>
      sdk.forProject(projectId!).errors.listReleases({
        queries: [Query.limit(limit), Query.offset(page * limit)],
      }),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    placeholderData: keepPreviousData,
  })
}

export type ReleaseInput = {
  environment?: string
  deploymentId?: string
  commit?: string
  url?: string
  dateReleased?: string
  status?: Models.ErrorRelease['status']
  notes?: string
}

export function useCreateRelease(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ version, ...input }: ReleaseInput & { version: string }) =>
      sdk.forProject(projectId).errors.createRelease({
        releaseId: ID.unique(),
        version,
        ...input,
        status: input.status as ErrorReleaseStatus | undefined,
      }),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: ['errors', 'releases', projectId],
      }),
  })
}

/** The version cannot change; every other field is sent as the form holds it. */
export function useUpdateRelease(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({
      releaseId,
      input,
    }: {
      releaseId: string
      input: ReleaseInput
    }) =>
      sdk.forProject(projectId).errors.updateRelease({
        releaseId,
        ...input,
        status: input.status as ErrorReleaseStatus | undefined,
      }),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: ['errors', 'releases', projectId],
      }),
  })
}

export function useDeleteRelease(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (releaseId: string) =>
      sdk.forProject(projectId).errors.deleteRelease({ releaseId }),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: ['errors', 'releases', projectId],
      }),
  })
}

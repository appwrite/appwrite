/**
 * React Query options for the Admin panel (`/admin`).
 *
 * Cloud's Admin API (`sdk.forAdmin()`) serves organizations, billing, threats,
 * blocks and caches. Console users come from the console project's Users
 * service, which operators (`impersonator` flag) may read. A project's own
 * resources come from `sdk.forProjectAs`, acting as one of its organization's
 * members. Every key starts with `admin`, so an action refreshes them all.
 */

import {
  keepPreviousData,
  queryOptions,
  useQueryClient,
} from '@tanstack/react-query'
import { useCallback } from 'react'
import { Query, UsageInterval, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { countByPeriod, lastDays, lastHours } from '@/lib/admin/periods'
import {
  RESOURCE_KINDS,
  type ResourceKind,
  type ResourceRow,
} from '@/lib/admin/resources'
import { ROWS_DEFAULT_PAGE_SIZE } from './constants'
import { resolveUsageListOrder } from '@/lib/usage/breakdown-limits'
import { scaleGaugeList } from '@/lib/usage/gauge-scale'
import { USAGE_EVENTS_METRICS_PER_REQUEST } from '@/lib/usage/usage-events-common'

export const ADMIN_PAGE_SIZE = ROWS_DEFAULT_PAGE_SIZE
const SEARCH_LIMIT = 6

export type AdminPage<T> = { items: T[]; total: number }

/** Refetch every Admin list and record on screen after an action. */
export function useAdminRefresh() {
  const queryClient = useQueryClient()
  return useCallback(
    () =>
      queryClient.refetchQueries({ queryKey: ['admin'], type: 'active' }),
    [queryClient],
  )
}

/** A 1-based page of a list and how many rows it holds. */
export type AdminPaging = { page: number; limit: number }

export const FIRST_PAGE: AdminPaging = { page: 1, limit: ADMIN_PAGE_SIZE }

/**
 * How long a page the operator left stays cached. The Console default drops
 * a query as soon as nothing reads it, so going back to a list or record
 * would start blank and load again; kept, it paints at once and refreshes
 * in place.
 */
const ADMIN_CACHE_TIME = 5 * 60 * 1000

function pageQueries({ page, limit }: AdminPaging, extra: string[]) {
  return [...extra, Query.limit(limit), Query.offset((page - 1) * limit)]
}

/** One equal query per filter set; a list matches any of its values. */
function equalFilters(filters: Record<string, string | string[] | undefined>) {
  return Object.entries(filters).flatMap(([key, value]) => {
    const values = (Array.isArray(value) ? value : [value ?? ''])
      .map((item) => item.trim())
      .filter(Boolean)
    return values.length ? [Query.equal(key, values)] : []
  })
}

/**
 * One page of an Admin list: `fetchPage` gets the queries to send. The last
 * page stays on screen while the next one loads.
 */
function adminList<T extends { $id: string }>(
  queryKey: readonly unknown[],
  paging: AdminPaging,
  fetchPage: (queries: string[]) => Promise<AdminPage<T>>,
  extra: string[] = [],
) {
  return queryOptions({
    queryKey: ['admin', ...queryKey, paging.page, paging.limit],
    queryFn: () => fetchPage(pageQueries(paging, extra)),
    placeholderData: keepPreviousData,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Search */

export type AdminSearchResults = {
  organizations: Models.Organization[]
  users: Models.User[]
  /** Exact matches on an ID-shaped term. */
  organizationById: Models.Organization | null
  userById: Models.User | null
}

const ID_SYMBOLS = '._-'

function isAlphanumeric(char: string) {
  return (char >= 'a' && char <= 'z') || (char >= 'A' && char <= 'Z') || (char >= '0' && char <= '9')
}

/**
 * A term shaped like an Appwrite ID: up to 36 letters, digits, `.`, `-` or
 * `_`, starting with a letter or digit. Only these are looked up by ID.
 */
export function isLookupTerm(term: string) {
  if (term.length === 0 || term.length > 36 || !isAlphanumeric(term[0]!)) return false
  for (const char of term) {
    if (!isAlphanumeric(char) && !ID_SYMBOLS.includes(char)) return false
  }
  return true
}

export function adminSearchQueryOptions(term: string) {
  const search = term.trim()
  return queryOptions({
    queryKey: ['admin', 'search', search],
    queryFn: async (): Promise<AdminSearchResults> => {
      const lookup = isLookupTerm(search)
      const [organizations, users, organizationById, userById] =
        await Promise.all([
          sdk
            .forAdmin()
            .listOrganizations({
              search,
              queries: [Query.limit(SEARCH_LIMIT)],
              total: false,
            })
            .then((r) => r.teams)
            .catch(() => []),
          sdk.forConsole.users
            .list({
              search,
              queries: [Query.limit(SEARCH_LIMIT)],
              total: false,
            })
            .then((r) => r.users)
            .catch(() => []),
          lookup
            ? sdk
                .forAdmin()
                .getOrganization({ organizationId: search })
                .catch(() => null)
            : Promise.resolve(null),
          lookup
            ? sdk.forConsole.users
                .get({ userId: search })
                .catch(() => null)
            : Promise.resolve(null),
        ])
      return { organizations, users, organizationById, userById }
    },
    enabled: search.length > 0,
    staleTime: 30 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Organizations */

export function adminOrganizationQueryOptions(organizationId: string) {
  return queryOptions({
    queryKey: ['admin', 'organization', organizationId],
    queryFn: () => sdk.forAdmin().getOrganization({ organizationId }),
    enabled: !!organizationId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

export function adminOrganizationProjectsQueryOptions(
  organizationId: string,
  search: string,
  paging: AdminPaging = FIRST_PAGE,
) {
  return adminList(
    ['organization', organizationId, 'projects', search],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listOrganizationProjects({
          organizationId,
          queries,
          search: search || undefined,
        })
        .then((r) => ({ items: r.projects, total: r.total })),
  )
}

export function adminOrganizationMembershipsQueryOptions(
  organizationId: string,
  search: string,
  paging: AdminPaging = FIRST_PAGE,
) {
  return adminList(
    ['organization', organizationId, 'memberships', search],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listOrganizationMemberships({
          organizationId,
          queries,
          search: search || undefined,
        })
        .then((r) => ({ items: r.memberships, total: r.total })),
  )
}

export function adminOrganizationDomainsQueryOptions(
  organizationId: string,
  search: string,
  paging: AdminPaging = FIRST_PAGE,
) {
  return adminList(
    ['organization', organizationId, 'domains', search],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listOrganizationDomains({
          organizationId,
          queries,
          search: search || undefined,
        })
        .then((r) => ({ items: r.domains, total: r.total })),
  )
}

export function adminOrganizationAggregationsQueryOptions(
  organizationId: string,
  paging: AdminPaging = FIRST_PAGE,
) {
  return adminList(
    ['organization', organizationId, 'aggregations'],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listOrganizationAggregations({ organizationId, queries })
        .then((r) => ({ items: r.aggregations, total: r.total })),
    [Query.orderDesc('$createdAt')],
  )
}

/**
 * The owner the Admin panel acts as to read an organization's projects: the
 * first confirmed owner, else any confirmed member.
 */
export function adminOrganizationActorsQueryOptions(organizationId: string) {
  return queryOptions({
    queryKey: ['admin', 'organization', organizationId, 'actors'],
    queryFn: async () => {
      const { memberships } = await sdk
        .forAdmin()
        .listOrganizationMemberships({
          organizationId,
          queries: [Query.limit(100)],
          total: false,
        })
      const confirmed = memberships.filter((m) => m.confirm && m.userId)
      return [
        ...confirmed.filter((m) => m.roles.includes('owner')),
        ...confirmed.filter((m) => !m.roles.includes('owner')),
      ]
    },
    enabled: !!organizationId,
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/**
 * A project of an organization by ID. There is no Admin route for one project,
 * so this searches the organization's projects and keeps the exact match.
 */
export function adminOrganizationProjectQueryOptions(
  organizationId: string | undefined,
  projectId: string,
) {
  return queryOptions({
    queryKey: ['admin', 'organization', organizationId, 'project', projectId],
    queryFn: async () => {
      const { projects } = await sdk.forAdmin().listOrganizationProjects({
        organizationId: organizationId!,
        search: projectId,
        queries: [Query.limit(ADMIN_PAGE_SIZE)],
        total: false,
      })
      return projects.find((p) => p.$id === projectId) ?? null
    },
    enabled: !!organizationId && !!projectId,
    staleTime: 30 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Pages read when looking for an organization's blocked projects. */
const BLOCKED_PROJECTS_MAX_PAGES = 20

/**
 * An organization's projects with a block on them or on a resource in them.
 * Blocks have no organization, but every project the Admin API lists carries
 * its blocks, so this reads all of the organization's projects.
 */
export function adminOrganizationBlockedProjectsQueryOptions(organizationId: string) {
  return queryOptions({
    queryKey: ['admin', 'organization', organizationId, 'blocked-projects'],
    queryFn: async () => {
      const limit = 100
      const blocked: Models.Project[] = []
      for (let page = 0; page < BLOCKED_PROJECTS_MAX_PAGES; page++) {
        const { projects } = await sdk.forAdmin().listOrganizationProjects({
          organizationId,
          queries: [Query.limit(limit), Query.offset(page * limit)],
          total: false,
        })
        blocked.push(...projects.filter((project) => project.blocks?.length))
        if (projects.length < limit) break
      }
      return blocked
    },
    enabled: !!organizationId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/**
 * The organization of a project nobody named one for: a threat recorded on
 * the project carries it.
 */
export function adminProjectOrganizationQueryOptions(projectId: string) {
  return queryOptions({
    queryKey: ['admin', 'project', projectId, 'organization'],
    queryFn: async () => {
      const { threats } = await sdk.forAdmin().listThreats({
        queries: [Query.equal('projectId', [projectId]), Query.limit(1)],
        total: false,
      })
      return threats[0]?.teamId || null
    },
    enabled: !!projectId,
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/**
 * A project's resources of one kind, listed through `sdk.forProjectAs` as the
 * organization member `actorId`. With `parentId`, the kind's children: a
 * bucket's files, a function's or site's deployments, a topic's subscribers.
 */
export function adminProjectResourcesQueryOptions(args: {
  projectId: string
  region: string | undefined
  actorId: string | undefined
  kind: ResourceKind
  parentId?: string
  search: string
  paging: AdminPaging
}) {
  const { projectId, region, actorId, kind, parentId, search, paging } = args
  const shown = parentId ? RESOURCE_KINDS[kind].child ?? kind : kind
  return queryOptions({
    queryKey: ['admin', 'project', projectId, 'resources', actorId, kind, parentId, search, paging.page, paging.limit],
    queryFn: async (): Promise<AdminPage<ResourceRow>> => {
      const result = await RESOURCE_KINDS[shown].list(
        sdk.forProjectAs(projectId, region, actorId!),
        { search, ...paging, parentId, parentKind: kind },
      )
      return { items: result.rows, total: result.total }
    },
    placeholderData: keepPreviousData,
    enabled: !!projectId && !!actorId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Usage, read as a member of the organization */

const DAY_MS = 24 * 60 * 60 * 1000

export type AdminProjectUsage = {
  /** Daily points per event metric, oldest first. */
  events: Map<string, Models.UsageDataPoint[]>
  /** Daily points per gauge metric (users, storage), oldest first; empty when gauges fail. */
  gauges: Map<string, Models.UsageDataPoint[]>
  from: string
  to: string
}

/**
 * A project's usage over the last `days` days, a point a day, through the
 * project's own usage API as `actorId` (`sdk.forProjectAs`): every event
 * metric in one request, the gauges in another.
 */
export function adminProjectUsageQueryOptions(args: {
  projectId: string
  region: string | undefined
  actorId: string | undefined
  metrics: readonly string[]
  gauges: readonly string[]
  days: number
}) {
  const { projectId, region, actorId, metrics, gauges, days } = args
  return queryOptions({
    queryKey: ['admin', 'project', projectId, 'usage', actorId, region, days, metrics, gauges],
    queryFn: async (): Promise<AdminProjectUsage> => {
      const end = new Date()
      const start = new Date(end.getTime() - (days - 1) * DAY_MS)
      start.setUTCHours(0, 0, 0, 0)
      const window = {
        interval: UsageInterval.OneDay,
        startAt: start.toISOString(),
        endAt: end.toISOString(),
        ...resolveUsageListOrder({
          interval: UsageInterval.OneDay,
          hasDimensions: false,
        }),
      }
      const usage = sdk.forProjectAs(projectId, region, actorId!).usage
      // The API takes a few metrics per request: ask in batches.
      const batches: string[][] = []
      for (let index = 0; index < metrics.length; index += USAGE_EVENTS_METRICS_PER_REQUEST) {
        batches.push(metrics.slice(index, index + USAGE_EVENTS_METRICS_PER_REQUEST))
      }
      const [events, levels] = await Promise.all([
        Promise.all(batches.map((batch) => usage.listEvents({ metrics: batch, ...window }))),
        usage
          .listGauges({ metrics: [...gauges], ...window })
          .then(scaleGaugeList)
          .catch(() => null),
      ])
      return {
        events: new Map(
          events.flatMap((list) => list.metrics).map((m) => [m.metric, m.points]),
        ),
        gauges: new Map((levels?.metrics ?? []).map((m) => [m.metric, m.points])),
        from: window.startAt,
        to: window.endAt,
      }
    },
    enabled: !!projectId && !!actorId,
    placeholderData: keepPreviousData,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

export type AdminOrganizationUsage = {
  usage: Models.UsageOrganization | null
  plan: Models.BillingPlan | null
  aggregation: Models.AggregationTeam | null
}

/**
 * An organization's usage in its current billing cycle, with its plan and
 * the cycle's aggregation for limits, read as console user `actorId`
 * (`sdk.forConsoleAs`). Each part fails alone: a plan without billing has
 * no aggregation.
 */
export function adminOrganizationUsageQueryOptions(
  organizationId: string,
  actorId: string | undefined,
  aggregationId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['admin', 'organization', organizationId, 'usage', actorId, aggregationId],
    queryFn: async (): Promise<AdminOrganizationUsage> => {
      const organizations = sdk.forConsoleAs(actorId!).organizations
      const [usage, plan, aggregation] = await Promise.all([
        organizations.getUsage({ organizationId }).catch(() => null),
        organizations.getPlan({ organizationId }).catch(() => null),
        aggregationId
          ? organizations
              .getAggregation({ organizationId, aggregationId, limit: 1, offset: 0 })
              .catch(() => null)
          : Promise.resolve(null),
      ])
      return { usage, plan, aggregation }
    },
    enabled: !!organizationId && !!actorId,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Staff */

/**
 * Console users with the `impersonator` flag. The `admin` flag is neither
 * returned nor queryable on console users, so admins cannot be listed.
 */
export function adminStaffQueryOptions(search: string, paging: AdminPaging = FIRST_PAGE) {
  return queryOptions({
    queryKey: ['admin', 'staff', search, paging.page, paging.limit],
    queryFn: async (): Promise<AdminPage<Models.User>> => {
      const result = await sdk.forConsole.users.list({
        queries: pageQueries(paging, [
          Query.equal('impersonator', [true]),
          Query.orderDesc('$createdAt'),
        ]),
        search: search || undefined,
      })
      return { items: result.users, total: result.total }
    },
    placeholderData: keepPreviousData,
    staleTime: 30 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Console users matching an email, a name or an ID, to add as staff. */
export function adminUserLookupQueryOptions(term: string) {
  const search = term.trim()
  return queryOptions({
    queryKey: ['admin', 'user-lookup', search],
    queryFn: async () => {
      const [byId, matches] = await Promise.all([
        isLookupTerm(search)
          ? sdk.forConsole.users.get({ userId: search }).catch(() => null)
          : Promise.resolve(null),
        sdk.forConsole.users
          .list({ search, queries: [Query.limit(SEARCH_LIMIT)], total: false })
          .then((r) => r.users)
          .catch(() => []),
      ])
      return byId
        ? [byId, ...matches.filter((user) => user.$id !== byId.$id)]
        : matches
    },
    enabled: search.length > 1,
    placeholderData: keepPreviousData,
    staleTime: 30 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Organizations matching a name or an ID, for pickers. */
export function adminOrganizationLookupQueryOptions(term: string) {
  const search = term.trim()
  return queryOptions({
    queryKey: ['admin', 'organization-lookup', search],
    queryFn: async () => {
      const [byId, matches] = await Promise.all([
        isLookupTerm(search)
          ? sdk.forAdmin().getOrganization({ organizationId: search }).catch(() => null)
          : Promise.resolve(null),
        sdk
          .forAdmin()
          .listOrganizations({ search, queries: [Query.limit(SEARCH_LIMIT)], total: false })
          .then((r) => r.teams)
          .catch(() => []),
      ])
      return byId ? [byId, ...matches.filter((team) => team.$id !== byId.$id)] : matches
    },
    enabled: search.length > 0,
    placeholderData: keepPreviousData,
    staleTime: 30 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Names: one request per page of rows, so lists show names over IDs */

function uniqueIds(ids: (string | undefined | null)[]) {
  return [...new Set(ids.filter((id): id is string => !!id))].sort()
}

/** Organizations by ID, for the names in a page of rows. */
export function adminOrganizationNamesQueryOptions(
  ids: (string | undefined | null)[],
) {
  const unique = uniqueIds(ids)
  return queryOptions({
    queryKey: ['admin', 'names', 'organizations', unique],
    queryFn: async () => {
      const { teams } = await sdk.forAdmin().listOrganizations({
        queries: [Query.equal('$id', unique), Query.limit(unique.length)],
        total: false,
      })
      return new Map(teams.map((team) => [team.$id, team]))
    },
    enabled: unique.length > 0,
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Console users by ID, for the names in a page of rows. */
export function adminUserNamesQueryOptions(ids: (string | undefined | null)[]) {
  const unique = uniqueIds(ids)
  return queryOptions({
    queryKey: ['admin', 'names', 'users', unique],
    queryFn: async () => {
      const { users } = await sdk.forConsole.users.list({
        queries: [Query.equal('$id', unique), Query.limit(unique.length)],
        total: false,
      })
      return new Map(users.map((user) => [user.$id, user]))
    },
    enabled: unique.length > 0,
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/**
 * Projects by ID within their organization: projects are listed per
 * organization only, so rows that carry both (threats) can name them.
 */
export function adminProjectNamesQueryOptions(
  pairs: { organizationId?: string | null; projectId?: string | null }[],
) {
  const byOrganization = new Map<string, Set<string>>()
  for (const { organizationId, projectId } of pairs) {
    if (!organizationId || !projectId) continue
    const set = byOrganization.get(organizationId) ?? new Set<string>()
    set.add(projectId)
    byOrganization.set(organizationId, set)
  }
  const groups = [...byOrganization.entries()]
    .map(([organizationId, ids]) => ({ organizationId, ids: [...ids].sort() }))
    .sort((a, b) => a.organizationId.localeCompare(b.organizationId))
  return queryOptions({
    queryKey: ['admin', 'names', 'projects', groups],
    queryFn: async () => {
      const lists = await Promise.all(
        groups.map(({ organizationId, ids }) =>
          sdk
            .forAdmin()
            .listOrganizationProjects({
              organizationId,
              queries: [Query.equal('$id', ids), Query.limit(ids.length)],
              total: false,
            })
            .then((r) => r.projects)
            .catch(() => []),
        ),
      )
      return new Map(lists.flat().map((project) => [project.$id, project]))
    },
    enabled: groups.length > 0,
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Cloud's cap on the values of one query. */
const QUERY_VALUES_MAX = 100

function chunks<T>(items: T[], size: number) {
  const out: T[][] = []
  for (let i = 0; i < items.length; i += size) out.push(items.slice(i, i + size))
  return out
}

/**
 * Projects known only by ID, such as those a Block all link names: looked up
 * in `organizationIds`, then in the organizations threats on them name.
 * Projects found in neither are left out.
 */
export function adminProjectsByIdQueryOptions(
  projectIds: (string | undefined | null)[],
  organizationIds: (string | undefined | null)[],
) {
  const projects = uniqueIds(projectIds)
  const organizations = uniqueIds(organizationIds)
  return queryOptions({
    queryKey: ['admin', 'names', 'projects-by-id', projects, organizations],
    queryFn: async () => {
      const found = new Map<string, Models.Project>()
      const missing = () => projects.filter((id) => !found.has(id))
      const lookIn = async (teams: string[]) => {
        const lists = await Promise.all(
          teams.flatMap((organizationId) =>
            chunks(missing(), QUERY_VALUES_MAX).map((ids) =>
              sdk
                .forAdmin()
                .listOrganizationProjects({
                  organizationId,
                  queries: [Query.equal('$id', ids), Query.limit(ids.length)],
                  total: false,
                })
                .then((r) => r.projects)
                .catch(() => []),
            ),
          ),
        )
        for (const project of lists.flat()) found.set(project.$id, project)
      }
      await lookIn(organizations)
      if (missing().length) {
        const lists = await Promise.all(
          chunks(missing(), QUERY_VALUES_MAX).map((ids) =>
            sdk
              .forAdmin()
              .listThreats({ queries: [Query.equal('projectId', ids), Query.limit(100)], total: false })
              .then((r) => r.threats)
              .catch(() => []),
          ),
        )
        const teams = uniqueIds(lists.flat().map((threat) => threat.teamId)).filter(
          (id) => !organizations.includes(id),
        )
        if (teams.length) await lookIn(teams)
      }
      return found
    },
    enabled: projects.length > 0,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Queues: threats, blocks, credits, invoices, payments */

export type AdminThreatFilters = {
  status?: string
  /** How it was found: scan, analysis, hash or manual. */
  type?: string
  resourceType?: string
  projectId?: string
  teamId?: string
  region?: string
  resourceId?: string
  /** Words in what a detection found, matched anywhere in `THREAT_FINDINGS`. */
  finding?: string
}

/** What a detection found. The Threats API matches these with `contains`. */
const THREAT_FINDINGS = ['description', 'scanDomain', 'scanVerdict', 'analysisVerdict', 'hashSignature']

function threatFilters({ finding, ...filters }: AdminThreatFilters) {
  const term = finding?.trim()
  return [
    ...equalFilters(filters),
    ...(term ? [Query.or(THREAT_FINDINGS.map((attribute) => Query.contains(attribute, term)))] : []),
  ]
}

export function adminThreatsQueryOptions(filters: AdminThreatFilters, paging: AdminPaging = FIRST_PAGE) {
  return adminList(
    ['threats', filters],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listThreats({ queries })
        .then((r) => ({ items: r.threats, total: r.total })),
    [...threatFilters(filters), Query.orderDesc('$createdAt')],
  )
}

/** Days and hours the Threats page charts. */
export const THREAT_DAYS = 30
export const THREAT_HOURS = 24

const THREAT_TIMES_PAGE_SIZE = 500

/** When every threat matching `queries` was reported, newest first. */
async function threatTimes(queries: string[]) {
  const times: string[] = []
  let cursor: string | undefined
  for (;;) {
    const { threats } = await sdk.forAdmin().listThreats({
      queries: [
        ...queries,
        Query.orderDesc('$createdAt'),
        Query.limit(THREAT_TIMES_PAGE_SIZE),
        ...(cursor ? [Query.cursorAfter(cursor)] : []),
      ],
      total: false,
    })
    times.push(...threats.map((threat) => threat.$createdAt))
    if (threats.length < THREAT_TIMES_PAGE_SIZE) return times
    cursor = threats[threats.length - 1]!.$id
  }
}

/**
 * Threats reported on each of the last 30 days and in each of the last 24
 * hours. A few a day come in, so both are counted from one read of the
 * month's threats rather than from a count request per bar.
 */
export function adminThreatCountsQueryOptions(filters: AdminThreatFilters) {
  const days = lastDays(THREAT_DAYS)
  const hours = lastHours(THREAT_HOURS)
  return queryOptions({
    queryKey: ['admin', 'threats', 'counts', filters, hours[0]!.toISOString()],
    queryFn: async (): Promise<{ days: AdminDailyCount[]; hours: AdminDailyCount[] }> => {
      const times = await threatTimes([
        ...threatFilters(filters),
        Query.greaterThanEqual('$createdAt', days[0]!.toISOString()),
      ])
      return { days: countByPeriod(times, days), hours: countByPeriod(times, hours) }
    },
    placeholderData: keepPreviousData,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

export function adminThreatQueryOptions(threatId: string) {
  return queryOptions({
    queryKey: ['admin', 'threat', threatId],
    queryFn: () => sdk.forAdmin().getThreat({ threatId }),
    enabled: !!threatId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

export type AdminBlockFilters = {
  /** One project, or any of several: Cloud takes up to 100 values. */
  projectId?: string | string[]
  resourceType?: string
  resourceId?: string
  threatId?: string
}

export function adminBlocksQueryOptions(filters: AdminBlockFilters, paging: AdminPaging = FIRST_PAGE) {
  return adminList(
    ['blocks', filters],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listBlocks({ queries })
        .then((r) => ({ items: r.blocks, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export type AdminWafRuleFilters = {
  action?: string
  /** `enabled` or `disabled`. */
  status?: string
  search?: string
}

/**
 * The Console's own WAF rules, lowest priority number first: the order the
 * firewall checks them in.
 */
export function adminWafRulesQueryOptions(filters: AdminWafRuleFilters, paging: AdminPaging = FIRST_PAGE) {
  const search = filters.search?.trim()
  return adminList(
    ['waf-rules', filters],
    paging,
    (queries) =>
      adminPreview
        .waf()
        .listRules({ queries, search: search || undefined, total: true })
        .then((r) => ({ items: r.rules, total: r.total })),
    [
      ...equalFilters({ action: filters.action }),
      ...(filters.status ? [Query.equal('enabled', [filters.status === 'enabled'])] : []),
      Query.orderAsc('priority'),
    ],
  )
}

export type AdminCreditFilters = { teamId?: string; status?: string }

export function adminCreditsQueryOptions(filters: AdminCreditFilters, paging: AdminPaging = FIRST_PAGE) {
  return adminList(
    ['credits', filters],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listCredits({ queries })
        .then((r) => ({ items: r.credits, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export type AdminInvoiceFilters = { teamId?: string; status?: string }

export function adminInvoicesQueryOptions(filters: AdminInvoiceFilters, paging: AdminPaging = FIRST_PAGE) {
  return adminList(
    ['invoices', filters],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listInvoices({ queries })
        .then((r) => ({ items: r.invoices, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export function adminInvoiceQueryOptions(invoiceId: string) {
  return queryOptions({
    queryKey: ['admin', 'invoice', invoiceId],
    queryFn: () => sdk.forAdmin().getInvoice({ invoiceId }),
    enabled: !!invoiceId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

export type AdminPaymentFilters = {
  teamId?: string
  invoiceId?: string
  status?: string
}

export function adminPaymentsQueryOptions(filters: AdminPaymentFilters, paging: AdminPaging = FIRST_PAGE) {
  return adminList(
    ['payments', filters],
    paging,
    (queries) =>
      sdk
        .forAdmin()
        .listPayments({ queries })
        .then((r) => ({ items: r.payments, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

/** Lists the dashboard counts and samples. */
export type AdminCountSource =
  | 'users'
  | 'organizations'
  | 'threats'
  | 'blocks'
  | 'credits'
  | 'invoices'
  | 'payments'

/**
 * Start of a window of `days` before now, on the hour, so a query key built
 * from it stays the same for an hour instead of changing every render.
 */
export function adminSince(days: number) {
  const hour = 60 * 60 * 1000
  return new Date(
    Math.floor(Date.now() / hour) * hour - days * 24 * hour,
  ).toISOString()
}

async function countOf(source: AdminCountSource, queries: string[]) {
  // A list still reads one row next to its total. Ordered by `$createdAt`,
  // a `$createdAt` window reads that row from its own index; in the default
  // order MySQL walks the primary key from the oldest record on busy days.
  const q = [...queries, Query.orderDesc('$createdAt'), Query.limit(1)]
  const admin = sdk.forAdmin()
  switch (source) {
    case 'users':
      return (await sdk.forConsole.users.list({ queries: q })).total
    case 'organizations':
      return (await admin.listOrganizations({ queries: q })).total
    case 'threats':
      return (await admin.listThreats({ queries: q })).total
    case 'blocks':
      return (await admin.listBlocks({ queries: q })).total
    case 'credits':
      return (await admin.listCredits({ queries: q })).total
    case 'invoices':
      return (await admin.listInvoices({ queries: q })).total
    case 'payments':
      return (await admin.listPayments({ queries: q })).total
  }
}

/** Total of a list for a dashboard figure or a badge, without its rows. */
export function adminCountQueryOptions(
  source: AdminCountSource,
  queries: string[] = [],
) {
  return queryOptions({
    queryKey: ['admin', 'count', source, queries],
    queryFn: () => countOf(source, queries),
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Records created on one local day, or in one local hour, from its start. */
export type AdminDailyCount = { day: string; count: number }

/**
 * Records created on each of the last `days` local days, today last: one
 * count per day, so no day is held back by the list's count limit.
 */
export function adminDailyCountsQueryOptions(
  source: 'users' | 'organizations',
  days = 14,
) {
  const today = new Date()
  today.setHours(0, 0, 0, 0)
  const bounds = Array.from({ length: days + 1 }, (_, index) => {
    const day = new Date(today)
    day.setDate(today.getDate() - days + 1 + index)
    return day.toISOString()
  })
  return queryOptions({
    queryKey: ['admin', 'daily', source, bounds[0], days],
    queryFn: (): Promise<AdminDailyCount[]> =>
      Promise.all(
        bounds.slice(0, -1).map(async (from, index) => ({
          day: from,
          count: await countOf(source, [
            Query.greaterThanEqual('$createdAt', from),
            Query.lessThan('$createdAt', bounds[index + 1]),
          ]),
        })),
      ),
    staleTime: 5 * 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** Total of a queue for a badge, filtered on equal values. */
export function adminQueueCountQueryOptions(
  queue: 'threats' | 'blocks' | 'credits' | 'invoices',
  filters: Record<string, string | undefined>,
) {
  return adminCountQueryOptions(queue, equalFilters(filters))
}

const RECENT_LIMIT = 5

/** The newest console users, for the dashboard. */
export function adminRecentUsersQueryOptions() {
  return queryOptions({
    queryKey: ['admin', 'recent', 'users'],
    queryFn: async () =>
      (
        await sdk.forConsole.users.list({
          queries: [Query.orderDesc('$createdAt'), Query.limit(RECENT_LIMIT)],
          total: false,
        })
      ).users,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** The newest organizations, for the dashboard. */
export function adminRecentOrganizationsQueryOptions() {
  return queryOptions({
    queryKey: ['admin', 'recent', 'organizations'],
    queryFn: async () =>
      (
        await sdk.forAdmin().listOrganizations({
          queries: [Query.orderDesc('$createdAt'), Query.limit(RECENT_LIMIT)],
          total: false,
        })
      ).teams,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** The latest failed payments, for the dashboard. */
export function adminRecentFailedPaymentsQueryOptions() {
  return queryOptions({
    queryKey: ['admin', 'recent', 'payments', 'failed'],
    queryFn: async () =>
      (
        await sdk.forAdmin().listPayments({
          queries: [
            Query.equal('status', ['failed']),
            Query.orderDesc('$createdAt'),
            Query.limit(RECENT_LIMIT),
          ],
          total: false,
        })
      ).payments,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** The latest open threats, for the dashboard. */
export function adminRecentOpenThreatsQueryOptions() {
  return queryOptions({
    queryKey: ['admin', 'recent', 'threats', 'open'],
    queryFn: async () =>
      (
        await sdk.forAdmin().listThreats({
          queries: [
            Query.equal('status', ['open']),
            Query.orderDesc('$createdAt'),
            Query.limit(RECENT_LIMIT),
          ],
          total: false,
        })
      ).threats,
    staleTime: 60 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/* Console users */

export function adminUserQueryOptions(userId: string) {
  return queryOptions({
    queryKey: ['admin', 'user', userId],
    queryFn: () => sdk.forConsole.users.get({ userId }),
    enabled: !!userId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

/** An organization a console user belongs to, with their roles in it. */
export type AdminUserOrganization = {
  $id: string
  /** The user's membership; missing when it could not be read. */
  membershipId?: string
  name: string
  /** Billing plan; missing without billing. */
  plan?: string
  /** Organization status (`active`, `readonly`, …); missing without billing. */
  status?: string
  members: number
  roles: string[]
  confirm: boolean
  joined: string
}

/**
 * The organizations a console user belongs to, read as that user: the Users
 * API keeps memberships from impersonators. Cloud refuses `teams.list` on the
 * console project, so it reads them from its organizations API, as the
 * Console's own organization list does. One more call per organization reads
 * the user's roles in it.
 */
export function adminUserOrganizationsQueryOptions(
  userId: string,
  paging: AdminPaging = FIRST_PAGE,
) {
  return queryOptions({
    ...adminList(['user', userId, 'organizations'], paging, async (queries) => {
      const consoleAs = sdk.forConsoleAs(userId)
      const { teams, total } = getActiveProfileFeatures().billing
        ? await consoleAs.organizations.list({ queries })
        : await consoleAs.teams.list({ queries })
      const items = await Promise.all(
        teams.map(async (team): Promise<AdminUserOrganization> => {
          const membership = await consoleAs.teams
            .listMemberships({
              teamId: team.$id,
              queries: [Query.equal('userId', [userId]), Query.limit(1)],
              total: false,
            })
            .then((r) => r.memberships[0])
            .catch(() => undefined)
          return {
            $id: team.$id,
            membershipId: membership?.$id,
            name: team.name,
            // Organizations carry these; plain teams (no billing) do not.
            plan: (team as { billingPlan?: string }).billingPlan,
            status: (team as { status?: string }).status,
            members: team.total,
            roles: membership?.roles ?? [],
            confirm: membership?.confirm ?? true,
            joined: membership?.joined || team.$createdAt,
          }
        }),
      )
      return { items, total }
    }),
    enabled: !!userId,
  })
}

export function adminUserSessionsQueryOptions(userId: string) {
  return queryOptions({
    queryKey: ['admin', 'user', userId, 'sessions'],
    // Read as the user: the Users API keeps sessions from impersonators.
    queryFn: () => sdk.forConsoleAs(userId).account.listSessions(),
    enabled: !!userId,
    staleTime: 15 * 1000,
    gcTime: ADMIN_CACHE_TIME,
    retry: false,
  })
}

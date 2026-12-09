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
import { Query, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  RESOURCE_KINDS,
  type ResourceKind,
  type ResourceRow,
} from '@/lib/admin/resources'
import { ROWS_DEFAULT_PAGE_SIZE } from './constants'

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

function pageQueries({ page, limit }: AdminPaging, extra: string[]) {
  return [...extra, Query.limit(limit), Query.offset((page - 1) * limit)]
}

function equalFilters(filters: Record<string, string | undefined>) {
  return Object.entries(filters)
    .filter(([, value]) => !!value?.trim())
    .map(([key, value]) => Query.equal(key, [value!.trim()]))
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
    retry: false,
  })
}

/* Queues: threats, blocks, credits, invoices, payments */

export type AdminThreatFilters = {
  status?: string
  resourceType?: string
  projectId?: string
  teamId?: string
  region?: string
  resourceId?: string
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
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export function adminThreatQueryOptions(threatId: string) {
  return queryOptions({
    queryKey: ['admin', 'threat', threatId],
    queryFn: () => sdk.forAdmin().getThreat({ threatId }),
    enabled: !!threatId,
    staleTime: 15 * 1000,
    retry: false,
  })
}

export type AdminBlockFilters = {
  projectId?: string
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

/** Total of a queue for a tile or a badge, without its rows. */
export function adminQueueCountQueryOptions(
  queue: 'threats' | 'blocks' | 'credits' | 'invoices',
  filters: Record<string, string | undefined>,
) {
  return queryOptions({
    queryKey: ['admin', 'count', queue, filters],
    queryFn: async () => {
      const queries = [...equalFilters(filters), Query.limit(1)]
      const admin = sdk.forAdmin()
      if (queue === 'threats') return (await admin.listThreats({ queries })).total
      if (queue === 'blocks') return (await admin.listBlocks({ queries })).total
      if (queue === 'credits') return (await admin.listCredits({ queries })).total
      return (await admin.listInvoices({ queries })).total
    },
    staleTime: 30 * 1000,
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
    retry: false,
  })
}

export function adminUserMembershipsQueryOptions(userId: string) {
  return queryOptions({
    queryKey: ['admin', 'user', userId, 'memberships'],
    queryFn: () =>
      sdk.forConsole.users.listMemberships({
        userId,
        queries: [Query.limit(100)],
      }),
    enabled: !!userId,
    staleTime: 15 * 1000,
    retry: false,
  })
}

export function adminUserSessionsQueryOptions(userId: string) {
  return queryOptions({
    queryKey: ['admin', 'user', userId, 'sessions'],
    queryFn: () => sdk.forConsole.users.listSessions({ userId }),
    enabled: !!userId,
    staleTime: 15 * 1000,
    retry: false,
  })
}

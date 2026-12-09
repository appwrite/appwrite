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
  infiniteQueryOptions,
  queryOptions,
  useQueryClient,
} from '@tanstack/react-query'
import { useCallback } from 'react'
import { Query, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  RESOURCE_KINDS,
  RESOURCE_PAGE_SIZE,
  type ResourceKind,
  type ResourceRow,
} from '@/lib/admin/resources'

export const ADMIN_PAGE_SIZE = 25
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

function pageQueries(cursor: string, extra: string[]) {
  return [
    ...extra,
    Query.limit(ADMIN_PAGE_SIZE),
    ...(cursor ? [Query.cursorAfter(cursor)] : []),
  ]
}

function nextCursor<T extends { $id: string }>(last: AdminPage<T>) {
  if (last.items.length < ADMIN_PAGE_SIZE) return undefined
  return last.items[last.items.length - 1]?.$id
}

function equalFilters(filters: Record<string, string | undefined>) {
  return Object.entries(filters)
    .filter(([, value]) => !!value?.trim())
    .map(([key, value]) => Query.equal(key, [value!.trim()]))
}

/** One paged Admin list: `fetchPage` gets the paging queries to send. */
function adminList<T extends { $id: string }>(
  queryKey: readonly unknown[],
  fetchPage: (queries: string[]) => Promise<AdminPage<T>>,
  extra: string[] = [],
) {
  return infiniteQueryOptions({
    queryKey: ['admin', ...queryKey],
    queryFn: ({ pageParam }) => fetchPage(pageQueries(pageParam, extra)),
    initialPageParam: '',
    getNextPageParam: nextCursor<T>,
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
) {
  return adminList(
    ['organization', organizationId, 'projects', search],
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
) {
  return adminList(
    ['organization', organizationId, 'memberships', search],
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
) {
  return adminList(
    ['organization', organizationId, 'domains', search],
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
) {
  return adminList(
    ['organization', organizationId, 'aggregations'],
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
}) {
  const { projectId, region, actorId, kind, parentId, search } = args
  const shown = parentId ? RESOURCE_KINDS[kind].child ?? kind : kind
  return infiniteQueryOptions({
    queryKey: ['admin', 'project', projectId, 'resources', actorId, kind, parentId, search],
    queryFn: async ({ pageParam }): Promise<AdminPage<ResourceRow>> => {
      const result = await RESOURCE_KINDS[shown].list(
        sdk.forProjectAs(projectId, region, actorId!),
        { search, cursor: pageParam, parentId, parentKind: kind },
      )
      return { items: result.rows, total: result.total }
    },
    initialPageParam: '',
    getNextPageParam: (last) =>
      last.items.length < RESOURCE_PAGE_SIZE ? undefined : last.items.at(-1)?.$id,
    enabled: !!projectId && !!actorId,
    staleTime: 15 * 1000,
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

export function adminThreatsQueryOptions(filters: AdminThreatFilters) {
  return adminList(
    ['threats', filters],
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

export function adminBlocksQueryOptions(filters: AdminBlockFilters) {
  return adminList(
    ['blocks', filters],
    (queries) =>
      sdk
        .forAdmin()
        .listBlocks({ queries })
        .then((r) => ({ items: r.blocks, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export type AdminCreditFilters = { teamId?: string; status?: string }

export function adminCreditsQueryOptions(filters: AdminCreditFilters) {
  return adminList(
    ['credits', filters],
    (queries) =>
      sdk
        .forAdmin()
        .listCredits({ queries })
        .then((r) => ({ items: r.credits, total: r.total })),
    [...equalFilters(filters), Query.orderDesc('$createdAt')],
  )
}

export type AdminInvoiceFilters = { teamId?: string; status?: string }

export function adminInvoicesQueryOptions(filters: AdminInvoiceFilters) {
  return adminList(
    ['invoices', filters],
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

export function adminPaymentsQueryOptions(filters: AdminPaymentFilters) {
  return adminList(
    ['payments', filters],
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

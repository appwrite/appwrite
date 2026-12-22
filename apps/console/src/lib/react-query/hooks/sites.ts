/**
 * React Query hooks for Sites
 *
 * Handles sites, deployments, logs, variables, frameworks, specifications, and domains.
 */

import {
  useQuery,
  useMutation,
  useQueryClient,
  queryOptions,
  keepPreviousData,
} from '@tanstack/react-query'
import { useMemo } from 'react'
import { z } from 'zod'
import { toast } from 'sonner'
import {
  Adapter,
  BuildRuntime,
  Framework,
  ProjectKeyScopes,
  ProxyResourceType,
  Query,
  ID,
  StatusCode,
} from '@appwrite.io/console'
import type {
  Models,
  TemplateReferenceType,
  VCSReferenceType,
} from '@appwrite.io/console'
import {
  buildAttributePrefixSearchQueries,
  buildIdLookupQueryBatches,
  fetchLookupBatches,
} from '@/lib/appwrite-id'
import { sdk } from '@/lib/appwrite/sdk'
import { translate } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { SpecificationType } from '@/lib/specifications'
import {
  fetchAllVariables,
  getVariableValueError,
  validateVariables,
} from '@/lib/variables'
import {
  MARKETING_SITE_TEMPLATES_PROJECT_ID,
  MARKETING_SITE_TEMPLATES_PAGE_SIZE,
  type SiteTemplateUseCase,
} from '@/lib/sites/site-template-wizard'
import {
  DEFAULT_STALE_TIME,
  LONG_STALE_TIME,
  DEFAULT_PAGE_SIZE,
} from './constants'
import { Dependencies } from './dependencies'
import { shareLatestDeployment } from '@/lib/utils/deployment-status'

// ============================================================================
// QUERY FUNCTIONS
// ============================================================================

export const SITES_DEFAULT_SORT_BY = '$createdAt'
export const SITES_DEFAULT_SORT_ORDER = 'desc' as const

/**
 * Query function to fetch sites for a project
 *
 * This is extracted so it can be reused in both hooks and route loaders.
 *
 * @param projectId - The project ID
 * @param page - Page number (0-indexed)
 * @param limit - Number of items per page
 * @param search - Optional search query
 * @returns Paginated sites with total count
 */
export async function fetchProjectSites(
  projectId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
  sortBy: string = SITES_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = SITES_DEFAULT_SORT_ORDER,
) {
  if (!projectId) {
    return { sites: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const orderQuery =
    sortOrder === 'asc' ? Query.orderAsc(sortBy) : Query.orderDesc(sortBy)
  const queries = [
    ...(filterQueries ?? []),
    ...buildAttributePrefixSearchQueries(['name', '$id'], search),
    orderQuery,
    Query.limit(limit),
    Query.offset(page * limit),
  ]

  const response = await projectSdk.sites.list({ queries })

  return {
    sites: response.sites || [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch a single site by ID
 */
export async function fetchProjectSite(
  projectId: string,
  siteId: string,
): Promise<Models.Site> {
  if (!projectId || !siteId) {
    throw new Error('Project ID and Site ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.get({ siteId })
}

/** Fetch sites by ID in a single list call. */
export async function fetchProjectSitesByIds(
  projectId: string,
  siteIds: string[],
): Promise<{ sites: Models.Site[] }> {
  if (!projectId || siteIds.length === 0) {
    return { sites: [] }
  }

  const projectSdk = sdk.forProject(projectId)
  const sites = await fetchLookupBatches(
    buildIdLookupQueryBatches(siteIds),
    async (queries) => (await projectSdk.sites.list({ queries })).sites ?? [],
  )

  return { sites }
}

/**
 * Build full site update params from current site and partial updates.
 * Use this for any sites.update() call so omitted fields are preserved
 * (API treats omitted optional params as "clear").
 */
export function buildSiteUpdateParams(
  site: Models.Site,
  updates: Partial<Models.Site>,
) {
  return {
    siteId: site.$id,
    name: site.name,
    enabled: site.enabled,
    logging: site.logging,
    timeout: site.timeout,
    installCommand: site.installCommand,
    buildCommand: site.buildCommand,
    startCommand: site.startCommand,
    outputDirectory: site.outputDirectory,
    fallbackFile: site.fallbackFile,
    installationId: site.installationId,
    providerRepositoryId: site.providerRepositoryId,
    providerBranch: site.providerBranch,
    providerSilentMode: site.providerSilentMode,
    providerRootDirectory: site.providerRootDirectory,
    providerBranches: site.providerBranches,
    providerPaths: site.providerPaths,
    buildSpecification: site.buildSpecification,
    runtimeSpecification: site.runtimeSpecification,
    deploymentRetention: site.deploymentRetention,
    ...updates,
    framework: z.enum(Framework).parse(updates.framework ?? site.framework),
    buildRuntime:
      updates.buildRuntime !== undefined
        ? z.enum(BuildRuntime).parse(updates.buildRuntime)
        : z.enum(BuildRuntime).safeParse(site.buildRuntime).data,
    adapter: updates.adapter
      ? z.enum(Adapter).parse(updates.adapter)
      : z.enum(Adapter).safeParse(updates.adapter ?? site.adapter).data,
    scopes:
      updates.scopes !== undefined
        ? z.array(z.enum(ProjectKeyScopes)).parse(updates.scopes)
        : z.array(z.enum(ProjectKeyScopes)).safeParse(site.scopes).data,
  }
}

/**
 * Query function to fetch site deployments
 */
export async function fetchSiteDeployments(
  projectId: string,
  siteId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  if (!projectId || !siteId) {
    return { deployments: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const queries = [
    ...(filterQueries ?? []),
    Query.orderDesc('$createdAt'),
    Query.limit(limit),
    Query.offset(page * limit),
  ]

  const response = await projectSdk.sites.listDeployments({
    siteId,
    queries,
  })

  return {
    deployments: response.deployments || [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch a single site deployment
 */
export async function fetchSiteDeployment(
  projectId: string,
  siteId: string,
  deploymentId: string,
): Promise<Models.Deployment> {
  if (!projectId || !siteId || !deploymentId) {
    throw new Error('Project ID, Site ID, and Deployment ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.getDeployment({ siteId, deploymentId })
}

/**
 * Query function to fetch site logs
 */
export async function fetchSiteLogs(
  projectId: string,
  siteId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  if (!projectId || !siteId) {
    return { logs: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const queries = [
    ...(filterQueries ?? []),
    Query.orderDesc('$createdAt'),
    Query.limit(limit),
    Query.offset(page * limit),
  ]

  const response = await projectSdk.sites.listLogs({
    siteId,
    queries,
  })

  // The API returns executions, not logs
  return {
    logs: response.executions ?? [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch a single site log (execution)
 */
export async function fetchSiteLog(
  projectId: string,
  siteId: string,
  logId: string,
): Promise<Models.Execution> {
  if (!projectId || !siteId || !logId) {
    throw new Error('Project ID, Site ID, and Log ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.getLog({ siteId, logId })
}

/**
 * Query function to fetch all site variables.
 * The API defaults to 25 per page; we page through the rest. UI paginates via `useSiteVariables` when a limit is set.
 */
export async function fetchSiteVariables(projectId: string, siteId: string) {
  if (!projectId || !siteId) {
    return { variables: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  return await fetchAllVariables((queries) =>
    projectSdk.sites.listVariables({ siteId, queries }),
  )
}

/**
 * Query function to fetch site frameworks
 */
export async function fetchSiteFrameworks(projectId: string) {
  if (!projectId) {
    return { frameworks: [], total: 0 }
  }

  const response =
    projectId === MARKETING_SITE_TEMPLATES_PROJECT_ID
      ? await sdk.forConsole.sites.listFrameworks()
      : await sdk.forProject(projectId).sites.listFrameworks()
  return {
    frameworks: response.frameworks || [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch site specifications (Cloud only)
 */
export async function fetchSiteSpecifications(
  projectId: string,
  type: SpecificationType = SpecificationType.Runtimes,
) {
  if (!projectId) {
    return { specifications: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const response = await projectSdk.sites.listSpecifications({ type })
  return {
    specifications: response.specifications || [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch site domains (proxy rules)
 */
export async function fetchSiteDomains(
  projectId: string,
  siteId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
) {
  if (!projectId || !siteId) {
    return { rules: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const trimmedSearch = search?.trim() || ''

  // The SDK's listRules has no text `search` param; match domain or `$id` in queries.
  const searchQueries = trimmedSearch
    ? [
        Query.or([
          Query.contains('domain', trimmedSearch.toLowerCase()),
          Query.startsWith('$id', trimmedSearch),
        ]),
      ]
    : []

  const fixedQueries = [
    Query.equal('type', ['deployment', 'redirect']),
    Query.equal('deploymentResourceType', 'site'),
    Query.equal('deploymentResourceId', siteId),
    Query.equal('trigger', 'manual'),
    ...(filterQueries ?? []),
    ...searchQueries,
    Query.orderDesc('$createdAt'),
    Query.limit(limit),
    Query.offset(page * limit),
  ]

  const response = await projectSdk.proxy.listRules({ queries: fixedQueries })

  return {
    rules: response.rules || [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch a single proxy rule
 */
export async function fetchProxyRule(
  projectId: string,
  ruleId: string,
): Promise<Models.ProxyRule> {
  if (!projectId || !ruleId) {
    throw new Error('Project ID and Rule ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.proxy.getRule({ ruleId })
}

/**
 * Query function to fetch proxy rules for a site deployment (project Console SDK).
 * Only rules for this deployment ID - deployment and redirect rows that reference it.
 */
export async function fetchDeploymentProxyRules(
  projectId: string,
  siteId: string,
  deploymentId: string,
) {
  if (!projectId || !siteId || !deploymentId) {
    return { rules: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  const queries = [
    Query.equal('type', ['deployment', 'redirect']),
    Query.equal('deploymentId', deploymentId),
    Query.equal('deploymentResourceType', 'site'),
    Query.equal('deploymentResourceId', siteId),
    Query.orderDesc('$createdAt'),
  ]

  const response = await projectSdk.proxy.listRules({ queries })

  return {
    rules: response.rules || [],
    total: response.total || 0,
  }
}

// ============================================================================
// QUERY OPTIONS
// ============================================================================

/**
 * Query options for fetching paginated sites for a project
 *
 * This can be used in both route loaders and hooks to ensure consistent query configuration.
 */
export function sitesQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
  sortBy: string = SITES_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = SITES_DEFAULT_SORT_ORDER,
) {
  return queryOptions({
    queryKey: [
      'sites',
      'project',
      projectId,
      page,
      limit,
      search,
      filterQueries,
      sortBy,
      sortOrder,
    ],
    queryFn: () =>
      fetchProjectSites(
        projectId!,
        page,
        limit,
        search,
        filterQueries,
        sortBy,
        sortOrder,
      ),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching a single site by ID
 */
export function siteQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['site', 'project', projectId, siteId],
    queryFn: () => fetchProjectSite(projectId!, siteId!),
    enabled: !!projectId && !!siteId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
    structuralSharing: shareLatestDeployment,
  })
}

/**
 * Query options for fetching site deployments
 */
export function siteDeploymentsQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  const hasFilters = filterQueries !== undefined && filterQueries.length > 0
  return queryOptions({
    queryKey: [
      'deployments',
      'site',
      projectId,
      siteId,
      page,
      limit,
      ...(hasFilters ? [filterQueries] : []),
    ],
    queryFn: () =>
      fetchSiteDeployments(projectId!, siteId!, page, limit, filterQueries),
    enabled: !!projectId && !!siteId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
    placeholderData: keepPreviousData,
  })
}

/**
 * Query options for fetching a single site deployment
 */
export function siteDeploymentQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  deploymentId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['deployment', 'site', projectId, siteId, deploymentId],
    queryFn: () => fetchSiteDeployment(projectId!, siteId!, deploymentId!),
    enabled: !!projectId && !!siteId && !!deploymentId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId && deploymentId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching site domains (proxy rules)
 */
export function siteDomainsQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
) {
  const hasFilters = filterQueries !== undefined && filterQueries.length > 0
  return queryOptions({
    queryKey: [
      'proxy-rules',
      'site',
      projectId,
      siteId,
      page,
      limit,
      search,
      ...(hasFilters ? [filterQueries] : []),
    ],
    queryFn: () =>
      fetchSiteDomains(projectId!, siteId!, page, limit, search, filterQueries),
    enabled: !!projectId && !!siteId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
    placeholderData: keepPreviousData,
  })
}

/**
 * Query options for fetching deployment proxy rules
 */
export function deploymentProxyRulesQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  deploymentId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['proxy-rules', 'deployment', projectId, siteId, deploymentId],
    queryFn: () =>
      fetchDeploymentProxyRules(projectId!, siteId!, deploymentId!),
    enabled: !!projectId && !!siteId && !!deploymentId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId && deploymentId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching site logs
 */
export function siteLogsQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  const hasFilters = filterQueries !== undefined && filterQueries.length > 0
  return queryOptions({
    queryKey: [
      'logs',
      'site',
      projectId,
      siteId,
      page,
      limit,
      ...(hasFilters ? [filterQueries] : []),
    ],
    queryFn: () =>
      fetchSiteLogs(projectId!, siteId!, page, limit, filterQueries),
    enabled: !!projectId && !!siteId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
    placeholderData: keepPreviousData,
  })
}

/**
 * Query options for fetching site variables
 */
export function siteVariablesQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['variables', 'site', projectId, siteId],
    queryFn: () => fetchSiteVariables(projectId!, siteId!),
    enabled: !!projectId && !!siteId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching site frameworks
 */
export function siteFrameworksQueryOptions(
  projectId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['frameworks', 'sites', projectId],
    queryFn: () => fetchSiteFrameworks(projectId!),
    enabled: !!projectId,
    staleTime: LONG_STALE_TIME, // Frameworks don't change often
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching site specifications
 */
export function siteSpecificationsQueryOptions(
  projectId: string | null | undefined,
  type: SpecificationType = SpecificationType.Runtimes,
) {
  return queryOptions({
    queryKey: ['specifications', 'site', projectId, type],
    queryFn: () => fetchSiteSpecifications(projectId!, type),
    enabled: !!projectId,
    staleTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Query options for fetching a single proxy rule
 */
export function proxyRuleQueryOptions(
  projectId: string | null | undefined,
  ruleId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['proxy-rule', 'project', projectId, ruleId],
    queryFn: () => fetchProxyRule(projectId!, ruleId!),
    enabled: !!projectId && !!ruleId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && ruleId ? 5 * 60 * 1000 : 0,
  })
}

// ============================================================================
// HOOKS
// ============================================================================

/**
 * Hook to fetch paginated sites for a project
 *
 * This is useful for displaying project sites with pagination and search.
 *
 * @param projectId - The project ID
 * @param page - Page number (0-indexed)
 * @param limit - Number of items per page
 * @param search - Optional search query
 * @returns Paginated sites with loading state
 */
export function useProjectSites(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
  sortBy: string = SITES_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = SITES_DEFAULT_SORT_ORDER,
) {
  const {
    data: sitesData,
    isLoading,
    isFetching,
    isFetched,
    error,
    refetch,
  } = useQuery(
    sitesQueryOptions(
      projectId,
      page,
      limit,
      search,
      filterQueries,
      sortBy,
      sortOrder,
    ),
  )

  const sites = useMemo(() => {
    if (!sitesData?.sites) return []
    return sitesData.sites
  }, [sitesData])

  const totalPages = useMemo(() => {
    if (!sitesData?.total) return 0
    return Math.ceil(sitesData.total / limit)
  }, [sitesData?.total, limit])

  return {
    sites,
    total: sitesData?.total || 0,
    totalPages,
    isLoading,
    isFetching,
    isFetched,
    error,
    refetch,
  }
}

/**
 * Hook to fetch a single site by ID
 */
export function useProjectSite(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  return useQuery(siteQueryOptions(projectId, siteId))
}

/**
 * Hook to fetch site deployments
 */
export function useSiteDeployments(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    siteDeploymentsQueryOptions(projectId, siteId, page, limit, filterQueries),
  )

  return {
    deployments: data?.deployments || [],
    total: data?.total || 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

/**
 * Hook to fetch a single site deployment
 */
export function useSiteDeployment(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  deploymentId: string | null | undefined,
) {
  return useQuery(siteDeploymentQueryOptions(projectId, siteId, deploymentId))
}

/**
 * Hook to fetch site logs
 */
export function useSiteLogs(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    siteLogsQueryOptions(projectId, siteId, page, limit, filterQueries),
  )

  return {
    logs: data?.logs || [],
    total: data?.total || 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

/**
 * Hook to fetch site variables.
 * When `limit` is omitted, `variables` is the full list. Otherwise it is the
 * current page. `allVariables` is always the full list.
 */
export function useSiteVariables(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit?: number,
) {
  const { data, isLoading, error, refetch } = useQuery(
    siteVariablesQueryOptions(projectId, siteId),
  )

  const all = useMemo(() => data?.variables ?? [], [data?.variables])

  const { variables, total } = useMemo(() => {
    const totalCount = all.length
    if (limit === undefined) {
      return { variables: all, total: totalCount }
    }
    const start = page * limit
    return {
      variables: all.slice(start, start + limit),
      total: totalCount,
    }
  }, [all, page, limit])

  return {
    variables,
    allVariables: all,
    total,
    isLoading,
    error,
    refetch,
  }
}

/**
 * Hook to fetch site frameworks
 */
export function useSiteFrameworks(projectId: string | null | undefined) {
  return useQuery(siteFrameworksQueryOptions(projectId))
}

/**
 * Hook to fetch site specifications
 */
export function useSiteSpecifications(
  projectId: string | null | undefined,
  type: SpecificationType = SpecificationType.Runtimes,
) {
  return useQuery(siteSpecificationsQueryOptions(projectId, type))
}

/**
 * Hook to fetch site domains (proxy rules)
 */
export function useSiteDomains(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  filterQueries?: string[],
) {
  const { data, isLoading, error, refetch } = useQuery(
    siteDomainsQueryOptions(
      projectId,
      siteId,
      page,
      limit,
      search,
      filterQueries,
    ),
  )

  return {
    rules: data?.rules || [],
    total: data?.total || 0,
    isLoading,
    error,
    refetch,
  }
}

/**
 * Hook to fetch a single proxy rule
 */
export function useProxyRule(
  projectId: string | null | undefined,
  ruleId: string | null | undefined,
) {
  return useQuery(proxyRuleQueryOptions(projectId, ruleId))
}

/**
 * Hook to fetch deployment proxy rules
 */
export function useDeploymentProxyRules(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  deploymentId: string | null | undefined,
) {
  const { data, isLoading, error, refetch } = useQuery(
    deploymentProxyRulesQueryOptions(projectId, siteId, deploymentId),
  )

  return {
    rules: data?.rules || [],
    total: data?.total || 0,
    isLoading,
    error,
    refetch,
  }
}

// ============================================================================
// MUTATIONS
// ============================================================================

/**
 * Cancel a site deployment build (stops the build, deployment remains with status canceled).
 *
 * @param projectId - The project ID
 * @param siteId - The site ID
 * @param deploymentId - The deployment ID
 */
export async function cancelSiteDeployment(
  projectId: string,
  siteId: string,
  deploymentId: string,
) {
  if (!projectId || !siteId || !deploymentId) {
    throw new Error('Project ID, Site ID, and Deployment ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.updateDeploymentStatus({
    siteId,
    deploymentId,
  })
}

/**
 * Query function to delete a site deployment
 *
 * This is extracted so it can be reused in both hooks and mutations.
 *
 * @param projectId - The project ID
 * @param siteId - The site ID
 * @param deploymentId - The deployment ID
 */
export async function deleteSiteDeployment(
  projectId: string,
  siteId: string,
  deploymentId: string,
) {
  if (!projectId || !siteId || !deploymentId) {
    throw new Error('Project ID, Site ID, and Deployment ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.deleteDeployment({ siteId, deploymentId })
}

/**
 * Hook to delete a site deployment
 */
export function useDeleteSiteDeployment(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (deploymentId: string) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      return await deleteSiteDeployment(projectId, siteId, deploymentId)
    },
    onSuccess: async () => {
      // Refetch deployments list so the UI updates (list uses refetchOnMount: false)
      await queryClient.refetchQueries({
        queryKey: Dependencies.DEPLOYMENTS,
      })
      await queryClient.refetchQueries({
        queryKey: Dependencies.SITE,
      })
    },
  })
}

/**
 * Delete a site log (execution) by its unique ID.
 */
export async function deleteSiteLog(
  projectId: string,
  siteId: string,
  logId: string,
) {
  if (!projectId || !siteId || !logId) {
    throw new Error('Project ID, Site ID, and Log ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.deleteLog({ siteId, logId })
}

/**
 * Hook to delete a site log
 */
export function useDeleteSiteLog(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (logId: string) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      return await deleteSiteLog(projectId, siteId, logId)
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['logs', 'site', projectId, siteId],
      })
    },
  })
}

/**
 * Hook to delete a site
 */
export function useDeleteSite(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (siteId: string) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      const projectSdk = sdk.forProject(projectId)
      await projectSdk.sites.delete({ siteId })
    },
    onSuccess: async () => {
      // Refetch sites list so the UI updates (list uses refetchOnMount: false)
      await queryClient.refetchQueries({
        queryKey: Dependencies.SITES,
      })
    },
  })
}

// ============================================================================
// SITE TEMPLATES QUERY FUNCTIONS
// ============================================================================

/**
 * Query function to fetch site templates
 *
 * @param projectId - The project ID
 * @param frameworks - Optional array of framework keys to filter by
 * @param useCases - Optional array of use case names to filter by
 * @param limit - Maximum number of templates to return (default: 100)
 * @param offset - Offset for pagination (default: 0)
 * @returns Templates list response from the API
 */
export async function fetchSiteTemplates(
  projectId: string,
  frameworks?: Framework[],
  useCases?: SiteTemplateUseCase[],
  limit: number = 100,
  offset: number = 0,
): Promise<Models.TemplateSiteList> {
  if (!projectId) {
    return { templates: [], total: 0 }
  }

  const queries = [Query.limit(limit), Query.offset(offset)]
  if (frameworks?.length)
    queries.push(Query.containsAny('frameworks', frameworks))
  if (useCases?.length) queries.push(Query.containsAny('useCases', useCases))
  const listParams = { queries }
  const response =
    projectId === MARKETING_SITE_TEMPLATES_PROJECT_ID
      ? await sdk.forConsole.sites.listTemplates(listParams)
      : await sdk.forProject(projectId).sites.listTemplates(listParams)

  return {
    templates: response.templates ? [...response.templates] : [],
    total: response.total || 0,
  }
}

/**
 * Query function to fetch a single site template by ID
 *
 * @param projectId - The project ID
 * @param templateId - The template ID
 * @returns Template details from the API
 */
export async function fetchSiteTemplate(
  projectId: string,
  templateId: string,
): Promise<Models.TemplateSite> {
  if (!projectId || !templateId) {
    throw new Error('Project ID and Template ID are required')
  }

  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.sites.getTemplate({ templateId })
}

// ============================================================================
// SITE TEMPLATES QUERY OPTIONS
// ============================================================================

/**
 * Query options for fetching site templates
 *
 * This can be used in both route loaders and hooks to ensure consistent query configuration.
 */
export function siteTemplatesQueryOptions(
  projectId: string | null | undefined,
  frameworks?: Framework[],
  useCases?: SiteTemplateUseCase[],
  limit: number = 100,
  offset: number = 0,
) {
  // Serialize arrays for stable query keys
  const frameworksKey =
    frameworks && frameworks.length > 0
      ? [...frameworks].sort().join(',')
      : null
  const useCasesKey =
    useCases && useCases.length > 0 ? [...useCases].sort().join(',') : null

  return queryOptions({
    queryKey: [
      'site-templates',
      'project',
      projectId,
      limit,
      offset,
      frameworksKey,
      useCasesKey,
    ],
    queryFn: () =>
      fetchSiteTemplates(projectId!, frameworks, useCases, limit, offset),
    enabled: !!projectId,
    staleTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Site templates for marketing visuals (public catalog via console project).
 */
export function marketingSiteTemplatesQueryOptions(
  frameworks?: Framework[],
  useCases?: SiteTemplateUseCase[],
  limit: number = MARKETING_SITE_TEMPLATES_PAGE_SIZE,
  offset: number = 0,
) {
  return siteTemplatesQueryOptions(
    MARKETING_SITE_TEMPLATES_PROJECT_ID,
    frameworks,
    useCases,
    limit,
    offset,
  )
}

/**
 * Query options for fetching a single site template
 */
export function siteTemplateQueryOptions(
  projectId: string | null | undefined,
  templateId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['site-template', 'project', projectId, templateId],
    queryFn: () => fetchSiteTemplate(projectId!, templateId!),
    enabled: !!projectId && !!templateId,
    staleTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && templateId ? 5 * 60 * 1000 : 0,
  })
}

// ============================================================================
// SITE TEMPLATES HOOKS
// ============================================================================

/**
 * Hook to fetch site templates
 *
 * @param projectId - The project ID
 * @param frameworks - Optional array of framework keys to filter by
 * @param useCases - Optional array of use case names to filter by
 * @param limit - Maximum number of templates to return (default: 100)
 * @param offset - Offset for pagination (default: 0)
 * @returns Templates list with loading state
 */
export function useSiteTemplates(
  projectId: string | null | undefined,
  frameworks?: Framework[],
  useCases?: SiteTemplateUseCase[],
  limit: number = 100,
  offset: number = 0,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    siteTemplatesQueryOptions(projectId, frameworks, useCases, limit, offset),
  )

  return {
    templates: data?.templates || [],
    total: data?.total || 0,
    data,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

/**
 * Hook to fetch a single site template
 *
 * @param projectId - The project ID
 * @param templateId - The template ID
 * @returns Template details with loading state
 */
export function useSiteTemplate(
  projectId: string | null | undefined,
  templateId: string | null | undefined,
) {
  return useQuery(siteTemplateQueryOptions(projectId, templateId))
}

// ============================================================================
// SITE CREATION MUTATIONS
// ============================================================================

/**
 * Interface for creating a new site
 */
export interface CreateSiteParams {
  siteId?: string
  name: string
  framework: string
  buildRuntime: string
  enabled?: boolean
  logging?: boolean
  timeout?: number
  installCommand?: string
  buildCommand?: string
  startCommand?: string
  outputDirectory?: string
  adapter?: string
  fallbackFile?: string
  installationId?: string
  providerRepositoryId?: string
  providerBranch?: string
  providerSilentMode?: boolean
  providerRootDirectory?: string
  buildSpecification?: string
  runtimeSpecification?: string
  scopes?: string[]
  /** Enables analytics right after create; `sites.create` has no such param. */
  analytics?: boolean
}

/**
 * Interface for creating a site variable
 */
export interface CreateSiteVariableParams {
  siteId: string
  key: string
  value: string
  secret?: boolean
}

/**
 * Hook to create a new site.
 * When siteId is omitted or empty, generates one via ID.unique() (API requires siteId).
 */
export function useCreateSite(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({ analytics, ...params }: CreateSiteParams) => {
      if (!projectId) {
        throw new Error('Project ID is required')
      }
      const projectSdk = sdk.forProject(projectId)
      const siteId =
        params.siteId && params.siteId.trim() !== ''
          ? params.siteId.trim()
          : ID.unique()
      const site = await projectSdk.sites.create({
        ...params,
        siteId,
        framework: z.enum(Framework).parse(params.framework),
        buildRuntime: z.enum(BuildRuntime).parse(params.buildRuntime),
        adapter: params.adapter
          ? z.enum(Adapter).parse(params.adapter)
          : undefined,
        scopes:
          params.scopes &&
          z.array(z.enum(ProjectKeyScopes)).parse(params.scopes),
      })
      if (!analytics) return site
      // Best effort: a refusal such as the Free plan's property limit must not fail the create.
      try {
        return await projectSdk.sites.updateAnalytics({
          siteId: site.$id,
          enabled: true,
        })
      } catch (error) {
        toast.error(
          getErrorMessage(error, translate('Failed to enable analytics')),
        )
        return site
      }
    },
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: Dependencies.SITES,
      })
      queryClient.invalidateQueries({
        queryKey: ['analytics', 'properties', projectId],
      })
    },
  })
}

/**
 * Turns a site's analytics on or off. Turning it on links a property named
 * after the site, creating one on first use, and injects the tracker into
 * pages served on the site's production domains. Turning it off stops the
 * injection and keeps the property and its data.
 */
export function useUpdateSiteAnalytics(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (enabled: boolean) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      return await sdk
        .forProject(projectId)
        .sites.updateAnalytics({ siteId, enabled })
    },
    // Awaited, so the mutation stays pending until a property the call
    // created is in the list: a card reading the list never flashes unlinked.
    onSuccess: async (site) => {
      queryClient.setQueryData(
        siteQueryOptions(projectId, siteId).queryKey,
        site,
      )
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: ['sites', 'project', projectId],
        }),
        queryClient.invalidateQueries({
          queryKey: ['analytics', 'properties', projectId],
        }),
      ])
    },
  })
}

/**
 * Hook to create a site variable
 */
export function useCreateSiteVariable(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (params: Omit<CreateSiteVariableParams, 'siteId'>) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      const validationError = validateVariables([
        { key: params.key.trim(), value: params.value },
      ])
      if (validationError) {
        throw new Error(validationError)
      }
      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.sites.createVariable({
        siteId,
        variableId: ID.unique(),
        key: params.key.trim(),
        value: params.value,
        secret: params.secret,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['variables', 'site', projectId, siteId],
      })
      // Env var changes set site.live=false; refresh parent so the redeploy alert shows
      await queryClient.refetchQueries({
        queryKey: ['site', 'project', projectId, siteId],
      })
      await queryClient.refetchQueries({
        queryKey: ['sites', 'project', projectId],
      })
    },
  })
}

/**
 * Hook to update a site variable
 */
export function useUpdateSiteVariable(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      variableId,
      key,
      value,
      secret,
    }: {
      variableId: string
      key: string
      value: string
      secret?: boolean
    }) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      if (!key.trim()) {
        throw new Error('Variable key is required')
      }
      // The key is the stored one rather than something just typed, so its
      // format is deliberately not checked: a variable created before the
      // identifier rule has to stay editable.
      const valueError = getVariableValueError(key, value)
      if (valueError) {
        throw new Error(valueError)
      }

      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.sites.updateVariable({
        siteId,
        variableId,
        key: key.trim(),
        value,
        secret,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['variables', 'site', projectId, siteId],
      })
      await queryClient.refetchQueries({
        queryKey: ['site', 'project', projectId, siteId],
      })
      await queryClient.refetchQueries({
        queryKey: ['sites', 'project', projectId],
      })
    },
  })
}

/**
 * Hook to delete a site variable
 */
export function useDeleteSiteVariable(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (variableId: string) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }

      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.sites.deleteVariable({
        siteId,
        variableId,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['variables', 'site', projectId, siteId],
      })
      await queryClient.refetchQueries({
        queryKey: ['site', 'project', projectId, siteId],
      })
      await queryClient.refetchQueries({
        queryKey: ['sites', 'project', projectId],
      })
    },
  })
}

/**
 * Interface for creating a VCS deployment
 */
export interface CreateVcsDeploymentParams {
  siteId: string
  type: VCSReferenceType
  reference: string
  activate?: boolean
}

/**
 * Hook to create a VCS deployment
 */
export function useCreateVcsDeployment(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (params: CreateVcsDeploymentParams) => {
      if (!projectId) {
        throw new Error('Project ID is required')
      }
      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.sites.createVcsDeployment({
        siteId: params.siteId,
        type: params.type,
        reference: params.reference,
        activate: params.activate,
      })
    },
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: Dependencies.DEPLOYMENTS,
      })
      queryClient.invalidateQueries({
        queryKey: Dependencies.SITE,
      })
    },
  })
}

/**
 * Interface for creating a template deployment
 */
export interface CreateTemplateDeploymentParams {
  siteId: string
  repository: string
  owner: string
  rootDirectory?: string
  type: TemplateReferenceType
  reference: string
  activate?: boolean
}

/**
 * Hook to create a template deployment
 */
export function useCreateTemplateDeployment(
  projectId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (params: CreateTemplateDeploymentParams) => {
      if (!projectId) {
        throw new Error('Project ID is required')
      }
      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.sites.createTemplateDeployment({
        siteId: params.siteId,
        repository: params.repository,
        owner: params.owner,
        rootDirectory: params.rootDirectory ?? '',
        type: params.type,
        reference: params.reference,
        activate: params.activate,
      })
    },
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: Dependencies.DEPLOYMENTS,
      })
      queryClient.invalidateQueries({
        queryKey: Dependencies.SITE,
      })
    },
  })
}

/**
 * Hook to create a site domain rule via proxy
 */
export function useCreateSiteDomain(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      domain,
      siteId,
    }: {
      domain: string
      siteId: string
    }) => {
      if (!projectId) {
        throw new Error('Project ID is required')
      }
      const projectSdk = sdk.forProject(projectId)
      return await projectSdk.proxy.createSiteRule({
        domain,
        siteId,
      })
    },
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: ['proxy-rules'],
      })
    },
  })
}

/**
 * Hook to create a site domain rule with ACTIVE, BRANCH, or REDIRECT behaviour
 */
export function useCreateSiteDomainRule(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (params: {
      domain: string
      siteId: string
      behaviour: 'active' | 'branch' | 'redirect'
      branch?: string
      redirectUrl?: string
      statusCode?: string
    }) => {
      if (!projectId) {
        throw new Error('Project ID is required')
      }
      const projectSdk = sdk.forProject(projectId)
      const { domain, siteId, behaviour, branch, redirectUrl, statusCode } =
        params
      const domainNorm = domain.trim().toLowerCase()

      if (behaviour === 'redirect') {
        if (!redirectUrl?.trim() || !statusCode) {
          throw new Error('Redirect URL and status code are required')
        }
        const codeMap: Record<
          string,
          (typeof StatusCode)[keyof typeof StatusCode]
        > = {
          '301': StatusCode.MovedPermanently,
          '302': StatusCode.Found,
          '307': StatusCode.TemporaryRedirect,
          '308': StatusCode.PermanentRedirect,
        }
        return await projectSdk.proxy.createRedirectRule({
          domain: domainNorm,
          url: redirectUrl.trim(),
          statusCode: codeMap[statusCode] ?? StatusCode.Found,
          resourceId: siteId,
          resourceType: ProxyResourceType.Site,
        })
      }

      if (behaviour === 'branch' && branch) {
        return await projectSdk.proxy.createSiteRule({
          domain: domainNorm,
          siteId,
          branch,
        })
      }

      return await projectSdk.proxy.createSiteRule({
        domain: domainNorm,
        siteId,
      })
    },
    onSuccess: async (_rule, { siteId }) => {
      // Refetch, not invalidate: the domains list is unmounted behind the
      // add route and uses refetchOnMount: false, so it would stay stale
      // when the wizard is left on its verify step.
      await queryClient.refetchQueries({
        queryKey: ['proxy-rules', 'site', projectId, siteId],
      })
      queryClient.invalidateQueries({
        queryKey: ['proxy-rules'],
      })
    },
  })
}

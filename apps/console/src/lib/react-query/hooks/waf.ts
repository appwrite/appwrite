/**
 * React Query hooks for Firewall (WAF service)
 */

import { useMemo } from 'react'
import {
  useMutation,
  useQuery,
  useQueries,
  useQueryClient,
  useMutationState,
  queryOptions,
  keepPreviousData,
  type QueryClient,
} from '@tanstack/react-query'
import {
  ID,
  Query,
  WafRuleAction,
  type Models,
  type Waf,
} from '@appwrite.io/console'
import type { FirewallRule } from '@/lib/firewall/types'
import type { FirewallSchedulePayload } from '@/lib/firewall/schedule'
import { sdk } from '@/lib/appwrite/sdk'
import { Dependencies } from './dependencies'
import { DEFAULT_PAGE_SIZE, DEFAULT_STALE_TIME } from './constants'
import {
  CHALLENGE_DIFFICULTY_DEFAULT,
  CHALLENGE_TTL_DEFAULT,
  challengeRuleFields,
  getRuleChallenge,
  type FirewallCreatableAction,
} from '@/lib/firewall/actions'
import {
  ATTACK_MODE_PRIORITY,
  ATTACK_MODE_RULE_DESCRIPTION,
  ATTACK_MODE_RULE_NAME,
  getAttackModeConditions,
  getAttackModeRuleId,
  isAttackModeRuleForResource,
  isAttackModeScope,
} from '@/lib/firewall/attack-mode'
import {
  fetchFirewallRuleImpact,
  buildFirewallUsageConditionSnapshots,
  buildFirewallResourceUsageQueries,
  draftsFromUsageConditionSnapshots,
  firewallConditionBreakdownDimension,
  mergeFirewallRuleImpactUnion,
  type FirewallRuleImpactData,
  type FirewallUsageConditionSnapshot,
} from '@/lib/firewall/usage'
import type {
  FirewallConditionAttribute,
  FirewallConditionDraft,
  FirewallResourceSelection,
  FirewallResourceType,
} from '@/lib/firewall/conditions'
import {
  firewallTrafficOverviewQueryOptions,
  requestsBreakdownQueryOptions,
  PREMIUM_GEO_REQUEST_DIMENSIONS,
} from './usage-events'
import {
  REQUESTS_BREAKDOWN_SECTIONS,
  type RequestsBreakdownSection,
} from '@/lib/usage/requests-breakdowns'
import type {
  UsageBreakdownItem,
  UsageEventBreakdownDimension,
} from '@/lib/usage/usage-events-common'
import { isHttpNotFoundError } from '@/lib/utils/error-formatting'
import type { DateRange } from 'react-day-picker'
import {
  DEFAULT_USAGE_CHART_INTERVAL,
  resolveUsageChartIntervalForRange,
  type UsageChartInterval,
} from '@/lib/usage/chart-interval'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import { getUsageLogRetentionHoursFromPlan } from '@/lib/usage/usage-log-retention'
import { fetchProjectFunctionsByIds } from './functions'
import { fetchProjectSitesByIds } from './sites'
import { fetchProject } from './projects'
import { organizationPlanQueryOptions } from './organizations'

export type CreateFirewallRuleInput = {
  ruleId?: string
  action: FirewallCreatableAction
  resourceType: string
  resourceId?: string
  name: string
  description?: string
  priority?: number
  enabled?: boolean
  /** Query condition strings (API expects an array). */
  conditions?: string[]
  limit?: number
  interval?: number
  /** Rate-limit bucket key: `ip` or `userId`. */
  key?: string
  /** Rate-limit algorithm: `fixedWindow`, `slidingWindow`, or `tokenBucket`. */
  strategy?: string
  /** Token-bucket burst capacity. */
  maxBucketSize?: number
  location?: string
  statusCode?: number
  challengeType?: string
  difficulty?: number
  ttl?: number
  /** Password challenges only. */
  password?: string
  /** Password challenges only: wrong guesses allowed per window. */
  attempts?: number
  /** Password challenges only: the window, in seconds. */
  attemptsInterval?: number
  /** When the rule is active. Leave out for always active. */
  schedule?: FirewallSchedulePayload
}

export type UpdateFirewallRuleInput = {
  ruleId: string
  action: WafRuleAction | string
  resourceType?: string
  resourceId?: string
  name?: string
  description?: string
  priority?: number
  enabled?: boolean
  conditions?: string[]
  limit?: number
  interval?: number
  /** Rate-limit bucket key: `ip` or `userId`. */
  key?: string
  /** Rate-limit algorithm: `fixedWindow`, `slidingWindow`, or `tokenBucket`. */
  strategy?: string
  /** Token-bucket burst capacity. */
  maxBucketSize?: number
  location?: string
  statusCode?: number
  challengeType?: string
  difficulty?: number
  ttl?: number
  /** Password challenges only. Leave out to keep the stored password. */
  password?: string
  /** Password challenges only: wrong guesses allowed per window. */
  attempts?: number
  /** Password challenges only: the window, in seconds. */
  attemptsInterval?: number
  /** Leave out to keep the stored schedule; an empty object removes it. */
  schedule?: FirewallSchedulePayload | Record<string, never>
}

function conditionsPayload(conditions?: string[]) {
  if (!conditions || conditions.length === 0) return undefined
  return conditions
}

function invalidateFirewallAttackMode(
  queryClient: ReturnType<typeof useQueryClient>,
  projectId: string | null | undefined,
) {
  queryClient.invalidateQueries({
    queryKey: ['firewall-attack-mode', 'project', projectId],
  })
}

export async function fetchFirewallRules(
  projectId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  resourceType?: FirewallResourceType,
  resourceId?: string,
) {
  if (!projectId) {
    return { rules: [] as FirewallRule[], total: 0 }
  }

  const queries = [
    Query.orderDesc('priority'),
    Query.limit(limit),
    Query.offset(page * limit),
  ]

  if (resourceType) {
    queries.unshift(Query.equal('resourceType', resourceType))
  }

  const normalizedResourceId = resourceId?.trim()
  if (normalizedResourceId && resourceType && resourceType !== 'api') {
    queries.unshift(Query.equal('resourceId', normalizedResourceId))
  }

  const response = await sdk.forProject(projectId).waf.listRules({
    queries,
    search: search?.trim() || undefined,
    total: true,
  })

  return {
    rules: response.rules || [],
    total: response.total || 0,
  }
}

/** Map of resource ID → display name from functions/sites list calls. */
export type FirewallResourceNameMap = Record<string, string>

function normalizeFirewallResourceIds(resourceIds: string[]): string[] {
  return [
    ...new Set(resourceIds.filter((id) => typeof id === 'string' && id.trim())),
  ].sort()
}

/**
 * Resolve function/site names for firewall rule grouping.
 * Makes one list call per resource type (functions + sites) in parallel with
 * the relevant IDs. Skips a side when that ID list is empty.
 */
export async function fetchFirewallResourceNames(
  projectId: string,
  idsByType: {
    functions?: string[]
    sites?: string[]
  },
): Promise<FirewallResourceNameMap> {
  const functionIds = normalizeFirewallResourceIds(idsByType.functions ?? [])
  const siteIds = normalizeFirewallResourceIds(idsByType.sites ?? [])
  if (!projectId || (functionIds.length === 0 && siteIds.length === 0)) {
    return {}
  }

  const [functionsResult, sitesResult] = await Promise.all([
    functionIds.length > 0
      ? fetchProjectFunctionsByIds(projectId, functionIds)
      : Promise.resolve({ functions: [] as Models.Function[] }),
    siteIds.length > 0
      ? fetchProjectSitesByIds(projectId, siteIds)
      : Promise.resolve({ sites: [] as Models.Site[] }),
  ])

  const names: FirewallResourceNameMap = {}
  for (const fn of functionsResult.functions) {
    names[fn.$id] = fn.name
  }
  for (const site of sitesResult.sites) {
    names[site.$id] = site.name
  }
  return names
}

export async function fetchFirewallRule(
  projectId: string,
  ruleId: string,
): Promise<FirewallRule> {
  if (!projectId || !ruleId) {
    throw new Error('Project ID and rule ID are required')
  }
  return await sdk.forProject(projectId).waf.getRule({ ruleId })
}

export function firewallRulesQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  resourceType?: FirewallResourceType,
  resourceId?: string,
) {
  const normalizedSearch = search?.trim() || undefined
  const normalizedResourceId = resourceId?.trim() || undefined
  return queryOptions({
    queryKey: [
      'firewall-rules',
      'project',
      projectId,
      page,
      limit,
      normalizedSearch,
      resourceType ?? null,
      normalizedResourceId ?? null,
    ],
    queryFn: () =>
      fetchFirewallRules(
        projectId!,
        page,
        limit,
        normalizedSearch,
        resourceType,
        normalizedResourceId,
      ),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    // Keep showing the previous list until the new search/page request finishes.
    placeholderData: keepPreviousData,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useFirewallRules(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  resourceType?: FirewallResourceType,
  resourceId?: string,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    firewallRulesQueryOptions(
      projectId,
      page,
      limit,
      search,
      resourceType,
      resourceId,
    ),
  )

  return {
    rules: data?.rules || [],
    total: data?.total || 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

export function firewallResourceNamesQueryOptions(
  projectId: string | null | undefined,
  resourceType: Extract<FirewallResourceType, 'functions' | 'sites'> | null,
  resourceIds: string[],
) {
  const ids = normalizeFirewallResourceIds(resourceIds)
  return queryOptions({
    queryKey: [
      'firewall-resource-names',
      'project',
      projectId,
      resourceType,
      ids,
    ],
    queryFn: () =>
      fetchFirewallResourceNames(projectId!, {
        functions: resourceType === 'functions' ? ids : undefined,
        sites: resourceType === 'sites' ? ids : undefined,
      }),
    enabled: !!projectId && !!resourceType && ids.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useFirewallResourceNames(
  projectId: string | null | undefined,
  resourceType: Extract<FirewallResourceType, 'functions' | 'sites'> | null,
  resourceIds: string[],
) {
  const { data, isLoading, isFetching } = useQuery(
    firewallResourceNamesQueryOptions(projectId, resourceType, resourceIds),
  )

  return {
    names: (data ?? {}) as FirewallResourceNameMap,
    isLoading,
    isFetching,
  }
}

/** Creates a rule through `waf`: a project's, or the console's own. */
async function createFirewallRule(waf: Waf, input: CreateFirewallRuleInput) {
  const ruleId = input.ruleId?.trim() || ID.unique()
  const base = {
    ruleId,
    resourceType: input.resourceType,
    name: input.name,
    resourceId: input.resourceId?.trim() || undefined,
    description: input.description?.trim() || undefined,
    priority: input.priority,
    enabled: input.enabled ?? true,
    conditions: conditionsPayload(input.conditions),
    schedule: input.schedule,
  }

  switch (input.action) {
    case WafRuleAction.Bypass:
      return waf.createBypassRule(base)
    case WafRuleAction.Deny:
      return waf.createDenyRule(base)
    case WafRuleAction.Challenge:
      return waf.createChallengeRule({ ...base, ...challengeRuleFields(input) })
    case WafRuleAction.RateLimit:
      return waf.createRateLimitRule({
        ...base,
        limit: input.limit ?? 100,
        interval: input.interval ?? 60,
        key: input.key,
        strategy: input.strategy,
        // Only meaningful for tokenBucket; ignored by the API otherwise.
        maxBucketSize:
          input.strategy === 'tokenBucket' ? input.maxBucketSize : undefined,
      })
    case WafRuleAction.Redirect:
      return waf.createRedirectRule({
        ...base,
        location: input.location?.trim() || '/',
        statusCode: input.statusCode ?? 302,
      })
    default:
      throw new Error(`Unsupported firewall action: ${input.action}`)
  }
}

/** Updates a rule through `waf`; fields left undefined keep their stored value. */
async function updateFirewallRule(waf: Waf, input: UpdateFirewallRuleInput) {
  const base = {
    ruleId: input.ruleId,
    resourceType: input.resourceType,
    resourceId: input.resourceId,
    name: input.name,
    description: input.description,
    priority: input.priority,
    enabled: input.enabled,
    conditions: conditionsPayload(input.conditions),
    schedule: input.schedule,
  }

  switch (input.action) {
    case WafRuleAction.Bypass:
      return waf.updateBypassRule(base)
    case WafRuleAction.Deny:
      return waf.updateDenyRule(base)
    case WafRuleAction.Challenge:
      return waf.updateChallengeRule({ ...base, ...challengeRuleFields(input) })
    case WafRuleAction.RateLimit:
      return waf.updateRateLimitRule({
        ...base,
        limit: input.limit,
        interval: input.interval,
        key: input.key,
        // strategy is immutable after creation, so it is never sent here.
        // maxBucketSize is only forwarded for existing token-bucket rules.
        maxBucketSize:
          input.strategy === 'tokenBucket' ? input.maxBucketSize : undefined,
      })
    case WafRuleAction.Redirect:
      return waf.updateRedirectRule({
        ...base,
        location: input.location,
        statusCode: input.statusCode,
      })
    default:
      throw new Error(`Unsupported firewall action: ${input.action}`)
  }
}

export function useCreateFirewallRule(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: CreateFirewallRuleInput) => {
      if (!projectId) throw new Error('Project ID is required')
      return createFirewallRule(sdk.forProject(projectId).waf, input)
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['firewall-rules', 'project', projectId],
      })
      queryClient.invalidateQueries({ queryKey: Dependencies.FIREWALL_RULES })
      invalidateFirewallAttackMode(queryClient, projectId)
    },
  })
}

export function useUpdateFirewallRule(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: UpdateFirewallRuleInput) => {
      if (!projectId) throw new Error('Project ID is required')
      return updateFirewallRule(sdk.forProject(projectId).waf, input)
    },
    onSuccess: async (_data, variables) => {
      await queryClient.refetchQueries({
        queryKey: ['firewall-rules', 'project', projectId],
      })
      queryClient.invalidateQueries({ queryKey: Dependencies.FIREWALL_RULES })
      queryClient.invalidateQueries({
        queryKey: ['firewall-rule', 'project', projectId, variables.ruleId],
      })
      invalidateFirewallAttackMode(queryClient, projectId)
    },
  })
}

export function useDeleteFirewallRule(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (ruleId: string) => {
      if (!projectId) throw new Error('Project ID is required')
      return await sdk.forProject(projectId).waf.deleteRule({ ruleId })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['firewall-rules', 'project', projectId],
      })
      queryClient.invalidateQueries({ queryKey: Dependencies.FIREWALL_RULES })
      invalidateFirewallAttackMode(queryClient, projectId)
    },
  })
}

export async function fetchAttackModeRule(
  projectId: string,
  resourceType: FirewallResourceType,
  resourceId?: string,
): Promise<FirewallRule | null> {
  if (!projectId) return null
  if (!isAttackModeScope(resourceType, resourceId)) return null

  const waf = sdk.forProject(projectId).waf
  const ruleId = getAttackModeRuleId(resourceId)

  try {
    const rule = await waf.getRule({ ruleId })
    if (isAttackModeRuleForResource(rule, resourceType, resourceId)) {
      return rule
    }
  } catch (error) {
    if (!isHttpNotFoundError(error)) throw error
  }

  const queries = [Query.equal('resourceType', resourceType), Query.limit(25)]
  const normalizedResourceId = resourceId?.trim()
  if (normalizedResourceId) {
    queries.unshift(Query.equal('resourceId', normalizedResourceId))
  }

  const response = await waf
    .listRules({
      queries,
      search: ATTACK_MODE_RULE_NAME,
      total: false,
    })
    .catch(() => null)

  return (
    (response?.rules || []).find((rule) =>
      isAttackModeRuleForResource(rule, resourceType, resourceId),
    ) ?? null
  )
}

export function attackModeRuleQueryOptions(
  projectId: string | null | undefined,
  resourceType: FirewallResourceType,
  resourceId?: string,
) {
  const normalizedResourceId = resourceId?.trim() || undefined
  return queryOptions({
    queryKey: [
      'firewall-attack-mode',
      'project',
      projectId,
      resourceType,
      normalizedResourceId ?? null,
    ],
    queryFn: () =>
      fetchAttackModeRule(projectId!, resourceType, normalizedResourceId),
    enabled:
      !!projectId && isAttackModeScope(resourceType, normalizedResourceId),
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useAttackModeRule(
  projectId: string | null | undefined,
  resourceType: FirewallResourceType,
  resourceId?: string,
) {
  const { data, isLoading, isFetching, error } = useQuery(
    attackModeRuleQueryOptions(projectId, resourceType, resourceId),
  )

  return {
    rule: data ?? null,
    isOn: data?.enabled === true,
    isLoading,
    isFetching,
    error,
  }
}

export function useSetFirewallAttackMode(
  projectId: string | null | undefined,
  resourceType: FirewallResourceType,
  resourceId?: string,
) {
  const queryClient = useQueryClient()
  const normalizedResourceId = resourceId?.trim() || undefined

  return useMutation({
    mutationFn: async (enabled: boolean) => {
      if (!projectId) throw new Error('Project ID is required')
      if (!isAttackModeScope(resourceType, normalizedResourceId)) {
        throw new Error('Attack mode is only available for sites')
      }

      const existing = await fetchAttackModeRule(
        projectId,
        resourceType,
        normalizedResourceId,
      )

      if (!enabled) {
        if (!existing?.enabled) return existing
        const challenge = getRuleChallenge(existing)
        return updateFirewallRule(sdk.forProject(projectId).waf, {
          ruleId: existing.$id,
          action: WafRuleAction.Challenge,
          enabled: false,
          resourceType: existing.resourceType || resourceType,
          resourceId: existing.resourceId,
          name: existing.name,
          description: existing.description,
          priority: existing.priority,
          difficulty: challenge?.difficulty ?? CHALLENGE_DIFFICULTY_DEFAULT,
          ttl: challenge?.ttl ?? CHALLENGE_TTL_DEFAULT,
        })
      }

      const conditions = getAttackModeConditions()
      if (existing) {
        const challenge = getRuleChallenge(existing)
        return updateFirewallRule(sdk.forProject(projectId).waf, {
          ruleId: existing.$id,
          action: WafRuleAction.Challenge,
          enabled: true,
          resourceType,
          resourceId: normalizedResourceId,
          name: ATTACK_MODE_RULE_NAME,
          description: ATTACK_MODE_RULE_DESCRIPTION,
          priority: ATTACK_MODE_PRIORITY,
          conditions,
          difficulty: challenge?.difficulty ?? CHALLENGE_DIFFICULTY_DEFAULT,
          ttl: challenge?.ttl ?? CHALLENGE_TTL_DEFAULT,
        })
      }

      return createFirewallRule(sdk.forProject(projectId).waf, {
        ruleId: getAttackModeRuleId(normalizedResourceId),
        action: WafRuleAction.Challenge,
        resourceType,
        resourceId: normalizedResourceId,
        name: ATTACK_MODE_RULE_NAME,
        description: ATTACK_MODE_RULE_DESCRIPTION,
        priority: ATTACK_MODE_PRIORITY,
        enabled: true,
        conditions,
        difficulty: CHALLENGE_DIFFICULTY_DEFAULT,
        ttl: CHALLENGE_TTL_DEFAULT,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['firewall-rules', 'project', projectId],
      })
      queryClient.invalidateQueries({ queryKey: Dependencies.FIREWALL_RULES })
      await queryClient.refetchQueries({
        queryKey: [
          'firewall-attack-mode',
          'project',
          projectId,
          resourceType,
          normalizedResourceId ?? null,
        ],
      })
    },
  })
}

export function firewallRuleImpactQueryOptions(
  projectId: string | null | undefined,
  conditions: FirewallConditionDraft[],
  resourceType: FirewallResourceType,
  resourceId?: string,
  dateRange?: DateRange,
  chartInterval?: UsageChartInterval,
  logRetentionHours?: number,
  action?: FirewallCreatableAction,
) {
  const normalizedResourceId = resourceId?.trim() || undefined
  const conditionSnapshots = buildFirewallUsageConditionSnapshots(conditions)
  const from = dateRange?.from?.toISOString()
  const to = dateRange?.to?.toISOString()

  return queryOptions({
    queryKey: [
      'firewall-impact',
      'project',
      projectId,
      resourceType,
      normalizedResourceId ?? '',
      conditionSnapshots,
      from ?? '',
      to ?? '',
      chartInterval ?? '',
      logRetentionHours ?? null,
      action ?? '',
    ] as const,
    queryFn: ({ queryKey }) => {
      const [
        ,
        ,
        impactProjectId,
        impactResourceType,
        impactResourceId,
        impactConditions,
        impactFrom,
        impactTo,
        impactChartInterval,
        impactLogRetentionHours,
        impactAction,
      ] = queryKey

      return fetchFirewallRuleImpact(String(impactProjectId), {
        conditions: draftsFromUsageConditionSnapshots(
          impactConditions as FirewallUsageConditionSnapshot[],
        ),
        resourceType: impactResourceType as FirewallResourceType,
        resourceId: impactResourceId ? String(impactResourceId) : undefined,
        dateRange: impactFrom
          ? {
              from: new Date(String(impactFrom)),
              to: impactTo ? new Date(String(impactTo)) : undefined,
            }
          : undefined,
        chartInterval: impactChartInterval
          ? (impactChartInterval as UsageChartInterval)
          : undefined,
        logRetentionHours:
          typeof impactLogRetentionHours === 'number'
            ? impactLogRetentionHours
            : undefined,
        action: impactAction
          ? (impactAction as FirewallCreatableAction)
          : undefined,
      })
    },
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

export function useFirewallRuleImpact(
  projectId: string | null | undefined,
  conditions: FirewallConditionDraft[],
  resourceType: FirewallResourceType,
  resourceId?: string,
  dateRange?: DateRange,
  chartInterval?: UsageChartInterval,
  logRetentionHours?: number,
  action?: FirewallCreatableAction,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    firewallRuleImpactQueryOptions(
      projectId,
      conditions,
      resourceType,
      resourceId,
      dateRange,
      chartInterval,
      logRetentionHours,
      action,
    ),
  )

  return {
    impact: data as FirewallRuleImpactData | undefined,
    isLoading,
    isFetching,
    isError: !!error,
    error,
    refetch,
  }
}

export function useFirewallRuleImpactUnion(
  projectId: string | null | undefined,
  conditionSets: FirewallConditionDraft[][],
  resourceType: FirewallResourceType,
  resourceId: string | undefined,
  dateRange: DateRange | undefined,
  chartInterval: UsageChartInterval | undefined,
  logRetentionHours: number | undefined,
  action: FirewallCreatableAction | undefined,
  enabled: boolean,
) {
  const queries = useQueries({
    queries: conditionSets.map((conditions) => ({
      ...firewallRuleImpactQueryOptions(
        projectId,
        conditions,
        resourceType,
        resourceId,
        dateRange,
        chartInterval,
        logRetentionHours,
        action,
      ),
      enabled: enabled && !!projectId,
    })),
  })

  const isLoading = queries.some((query) => query.isLoading)
  const isFetching = queries.some((query) => query.isFetching)
  const isError = enabled && queries.some((query) => query.isError)
  const error = queries.find((query) => query.error)?.error
  const impactDataKey = queries
    .map((query) => query.dataUpdatedAt ?? 0)
    .join(',')
  const impact = useMemo(() => {
    if (!enabled || conditionSets.length === 0) return undefined
    const results = queries
      .map((query) => query.data as FirewallRuleImpactData | undefined)
      .filter((data): data is FirewallRuleImpactData => data != null)
    if (results.length !== conditionSets.length) return undefined
    return mergeFirewallRuleImpactUnion(results)
  }, [enabled, conditionSets.length, impactDataKey, queries])

  return {
    impact,
    isLoading,
    isFetching,
    isError,
    error,
    refetch: () => Promise.all(queries.map((query) => query.refetch())),
  }
}

export type FirewallConditionBreakdownEntry = {
  attribute: FirewallConditionAttribute
  section: RequestsBreakdownSection
  items: UsageBreakdownItem[]
  isLoading: boolean
  isError: boolean
  error: unknown
}

/**
 * One usage breakdown per distinct condition attribute that maps to a usage
 * dimension, scoped to the rule's resource. Mirrors the usage requests cards so
 * the rule builder can show what values exist for a selected attribute. Skips
 * attributes with no usage dimension (headers / query keys, continent, state,
 * and the request/extended-geo attributes) - those simply render no graph.
 *
 * `allowPremiumGeo` should be false on self-hosted, where the CE backend does
 * not enumerate the premium geo dimensions - the same gate the usage requests
 * cards apply - so a city/network condition doesn't send an unsupported request.
 */
export function useFirewallConditionBreakdowns(
  projectId: string | null | undefined,
  conditions: FirewallConditionDraft[],
  resourceType: FirewallResourceType,
  resourceId: string | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  allowPremiumGeo = true,
  logRetentionHours?: number,
): FirewallConditionBreakdownEntry[] {
  const entries = useMemo(() => {
    // Non-API scopes must target a specific resource; without a resourceId the
    // breakdown would aggregate every function/site in the project and present a
    // project-wide distribution as evidence for an incomplete rule target.
    if (resourceType !== 'api' && !resourceId?.trim()) return []

    const seen = new Set<UsageEventBreakdownDimension>()
    const result: {
      attribute: FirewallConditionAttribute
      dimension: UsageEventBreakdownDimension
      section: RequestsBreakdownSection
    }[] = []
    for (const condition of conditions) {
      const dimension = firewallConditionBreakdownDimension(condition.attribute)
      if (!dimension || seen.has(dimension)) continue
      // Self-hosted backends reject premium geo dimensions; skip them so the
      // card doesn't render an error instead of following the premium gate.
      if (!allowPremiumGeo && PREMIUM_GEO_REQUEST_DIMENSIONS.has(dimension)) {
        continue
      }
      const section = REQUESTS_BREAKDOWN_SECTIONS.find(
        (candidate) => candidate.dimension === dimension,
      )
      if (!section) continue
      seen.add(dimension)
      result.push({ attribute: condition.attribute, dimension, section })
    }
    return result
  }, [conditions, resourceType, resourceId, allowPremiumGeo])

  const filterQueries = useMemo(
    () => buildFirewallResourceUsageQueries(resourceType, resourceId),
    [resourceType, resourceId],
  )

  const queries = useQueries({
    queries: entries.map((entry) => ({
      ...requestsBreakdownQueryOptions(
        projectId,
        dateRange,
        entry.dimension,
        filterQueries,
        logRetentionHours,
      ),
      // The base options keep previous data per-project as placeholder, which
      // would show a different resource's breakdown while switching
      // functions/sites. Drop the placeholder so a resource switch shows a
      // loading state instead of stale cross-resource data.
      placeholderData: undefined,
      enabled: enabled && !!projectId,
    })),
  })

  return useMemo(
    () =>
      entries.map((entry, index) => {
        const query = queries[index]
        return {
          attribute: entry.attribute,
          section: entry.section,
          items: query.data ?? [],
          isLoading: query.isPending && !query.data && !query.isError,
          isError: query.isError,
          error: query.error,
        }
      }),
    [entries, queries],
  )
}

/**
 * Prefetch a Firewall tab: the rules for its scope, the unfiltered total the
 * plan limit counts, the attack mode rule, and (in the background) traffic.
 * Call from the function and site Firewall tab loaders, and the project
 * Firewall page's API tab.
 */
export async function prefetchFirewallTabData(
  queryClient: QueryClient,
  projectId: string,
  selection: FirewallResourceSelection,
) {
  const project = await queryClient.ensureQueryData({
    queryKey: ['project', projectId],
    queryFn: () => fetchProject(projectId),
    staleTime: 5 * 60 * 1000,
  })

  const plan = project?.teamId
    ? await queryClient
        .ensureQueryData(organizationPlanQueryOptions(project.teamId))
        .catch(() => undefined)
    : undefined

  const dateRange = getStableUsageChartDateRange()
  const chartInterval = resolveUsageChartIntervalForRange(
    DEFAULT_USAGE_CHART_INTERVAL,
    dateRange,
    plan,
  )
  const logRetentionHours = getUsageLogRetentionHoursFromPlan(plan)

  await Promise.all([
    queryClient.ensureQueryData(
      firewallRulesQueryOptions(
        projectId,
        0,
        DEFAULT_PAGE_SIZE,
        undefined,
        selection.resourceType,
        selection.resourceId,
      ),
    ),
    // Unfiltered total for plan limit checks.
    queryClient.ensureQueryData(
      firewallRulesQueryOptions(projectId, 0, DEFAULT_PAGE_SIZE, undefined),
    ),
    ...(isAttackModeScope(selection.resourceType, selection.resourceId)
      ? [
          queryClient.ensureQueryData(
            attackModeRuleQueryOptions(
              projectId,
              selection.resourceType,
              selection.resourceId,
            ),
          ),
        ]
      : []),
  ])

  // Usage is non-critical: prefetch in background so a slow usage API does not
  // block the rules list or navigation.
  void queryClient
    .prefetchQuery(
      firewallTrafficOverviewQueryOptions(
        projectId,
        dateRange,
        chartInterval,
        logRetentionHours,
        selection.resourceType,
        selection.resourceId,
      ),
    )
    .catch(() => undefined)
}

// Console WAF rules: the firewall rules for the console itself. They go
// through the console client's WAF service, so every request carries
// `X-Appwrite-Project: console`; the server only answers operators.

export type CreateConsoleWafRuleInput = Omit<
  CreateFirewallRuleInput,
  'resourceType' | 'resourceId'
>

export type UpdateConsoleWafRuleInput = Omit<
  UpdateFirewallRuleInput,
  'resourceType' | 'resourceId'
>

const CONSOLE_WAF_RULES_KEY = ['firewall-rules', 'console'] as const
const UPDATE_CONSOLE_WAF_RULE_KEY = [
  ...CONSOLE_WAF_RULES_KEY,
  'update',
] as const
const CONSOLE_WAF_RULES_PAGE_SIZE = 100

/** Every console WAF rule, lowest priority number (runs first) first. */
export async function fetchConsoleWafRules(): Promise<Models.WafRuleList> {
  const rules: FirewallRule[] = []
  for (;;) {
    const page = await sdk.forConsole.waf.listRules({
      queries: [
        Query.orderAsc('priority'),
        Query.limit(CONSOLE_WAF_RULES_PAGE_SIZE),
        Query.offset(rules.length),
      ],
      total: true,
    })
    rules.push(...page.rules)
    if (
      page.rules.length < CONSOLE_WAF_RULES_PAGE_SIZE ||
      rules.length >= page.total
    ) {
      return { total: rules.length, rules }
    }
  }
}

export function createConsoleWafRule(input: CreateConsoleWafRuleInput) {
  return createFirewallRule(sdk.forConsole.waf, {
    ...input,
    resourceType: 'api',
  })
}

export function updateConsoleWafRule(input: UpdateConsoleWafRuleInput) {
  return updateFirewallRule(sdk.forConsole.waf, input)
}

export async function deleteConsoleWafRule(ruleId: string): Promise<void> {
  await sdk.forConsole.waf.deleteRule({ ruleId })
}

export function consoleWafRulesQueryOptions() {
  return queryOptions({
    queryKey: CONSOLE_WAF_RULES_KEY,
    queryFn: fetchConsoleWafRules,
    staleTime: 15 * 1000,
    retry: false,
    refetchOnWindowFocus: false,
  })
}

export function useConsoleWafRules(options?: { enabled?: boolean }) {
  return useQuery({
    ...consoleWafRulesQueryOptions(),
    enabled: options?.enabled ?? true,
  })
}

export function useCreateConsoleWafRule() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: createConsoleWafRule,
    retry: false,
    onSuccess: async () => {
      await queryClient.refetchQueries({ queryKey: CONSOLE_WAF_RULES_KEY })
    },
  })
}

function setCachedConsoleRuleEnabled(
  queryClient: QueryClient,
  ruleId: string,
  enabled: boolean,
) {
  queryClient.setQueryData<Models.WafRuleList>(
    CONSOLE_WAF_RULES_KEY,
    (list) =>
      list && {
        ...list,
        rules: list.rules.map((rule) =>
          rule.$id === ruleId ? { ...rule, enabled } : rule,
        ),
      },
  )
}

/**
 * Updates a console WAF rule. A change to `enabled` shows in the list at once
 * and rolls back if the request fails.
 */
export function useUpdateConsoleWafRule() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationKey: UPDATE_CONSOLE_WAF_RULE_KEY,
    mutationFn: updateConsoleWafRule,
    retry: false,
    onMutate: async (input) => {
      if (input.enabled === undefined) return { previousEnabled: undefined }
      await queryClient.cancelQueries({ queryKey: CONSOLE_WAF_RULES_KEY })
      const previousEnabled = queryClient
        .getQueryData<Models.WafRuleList>(CONSOLE_WAF_RULES_KEY)
        ?.rules.find((rule) => rule.$id === input.ruleId)?.enabled
      setCachedConsoleRuleEnabled(queryClient, input.ruleId, input.enabled)
      return { previousEnabled }
    },
    onError: (_error, input, context) => {
      // Only this rule: another rule's toggle may still be in flight.
      if (context?.previousEnabled !== undefined) {
        setCachedConsoleRuleEnabled(
          queryClient,
          input.ruleId,
          context.previousEnabled,
        )
      }
    },
    onSettled: async () => {
      // Refetch once the last overlapping update settles, so an earlier
      // response does not overwrite a toggle that is still in flight.
      if (
        queryClient.isMutating({ mutationKey: UPDATE_CONSOLE_WAF_RULE_KEY }) ===
        1
      ) {
        await queryClient.invalidateQueries({
          queryKey: CONSOLE_WAF_RULES_KEY,
        })
      }
    },
  })
}

/** IDs of console WAF rules with an update in flight. */
export function usePendingConsoleWafRuleIds(): Set<string> {
  const ruleIds = useMutationState({
    filters: { mutationKey: UPDATE_CONSOLE_WAF_RULE_KEY, status: 'pending' },
    select: (mutation) =>
      (mutation.state.variables as UpdateConsoleWafRuleInput | undefined)
        ?.ruleId,
  })
  return new Set(ruleIds.filter((id): id is string => !!id))
}

export function useDeleteConsoleWafRule() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: deleteConsoleWafRule,
    retry: false,
    onSuccess: async () => {
      await queryClient.refetchQueries({ queryKey: CONSOLE_WAF_RULES_KEY })
    },
  })
}

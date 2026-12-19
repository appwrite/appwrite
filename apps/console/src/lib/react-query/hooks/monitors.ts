/**
 * React Query hooks for monitors and the alerts they raise.
 */

import { useCallback, useMemo } from 'react'
import {
  infiniteQueryOptions,
  keepPreviousData,
  queryOptions,
  type InfiniteData,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import {
  ID,
  Query,
  type MonitorMethod,
  type MonitorRecord,
  type MonitorSeverity,
  type MonitorTlsMode,
} from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  parseMonitor,
  type Alert,
  type AlertMetric,
  type AlertResourceType,
  type EscalationInput,
  type MonitorInput,
  type MonitorType,
  type ParsedMonitor,
  type ProbeMonitorChanges,
  type ProbeMonitorInput,
} from '@/lib/appwrite/monitors'
import { PROBE_TYPES } from '@/lib/alerts/probes'
import { fetchAlertSeries, hasSeries } from '@/lib/alerts/series'
import { DEFAULT_STALE_TIME } from './constants'
import { nextCursorAfter } from './cursor'

/** The API caps a page at 100; the tabs list them all client-side like webhooks. */
const PAGE_LIMIT = 100

/**
 * The SDK types its enums as TypeScript enums, which a string literal does not
 * assign to; the console's unions hold the same strings.
 */
function withSdkEnums<
  T extends {
    method?: string
    record?: string
    tlsMode?: string
    severity?: string
  },
>(params: T) {
  return params as Omit<T, 'method' | 'record' | 'tlsMode' | 'severity'> & {
    method?: MonitorMethod
    record?: MonitorRecord
    tlsMode?: MonitorTlsMode
    severity?: MonitorSeverity
  }
}

export async function fetchMonitors(projectId: string) {
  if (!projectId) {
    return { monitors: [] as ParsedMonitor[], total: 0 }
  }
  const response = await sdk.forProject(projectId).monitors.list({
    queries: [Query.orderDesc('$createdAt'), Query.limit(PAGE_LIMIT)],
  })
  return {
    monitors: (response.monitors ?? []).map(parseMonitor),
    total: response.total ?? 0,
  }
}

/** How many usage monitors the project holds, which its plan's `monitors` cap counts. */
export function usageMonitorCountQueryOptions(
  projectId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['monitors', 'project', projectId, 'usage-count'],
    queryFn: async () => {
      const response = await sdk.forProject(projectId!).monitors.list({
        queries: [Query.equal('type', ['usage']), Query.limit(1)],
      })
      return response.total ?? 0
    },
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

export async function fetchMonitor(
  projectId: string,
  monitorId: string,
): Promise<ParsedMonitor> {
  return parseMonitor(
    await sdk.forProject(projectId).monitors.get({ monitorId }),
  )
}

/** One monitor, under the list's key so updates that refetch the list refresh it too. */
export function monitorQueryOptions(projectId: string, monitorId: string) {
  return queryOptions({
    queryKey: ['monitors', 'project', projectId, 'monitor', monitorId],
    queryFn: () => fetchMonitor(projectId, monitorId),
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

export function monitorsQueryOptions(projectId: string | null | undefined) {
  return queryOptions({
    queryKey: ['monitors', 'project', projectId],
    queryFn: () => fetchMonitors(projectId!),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useMonitors(projectId: string | null | undefined) {
  const { data, isLoading, error, refetch } = useQuery(
    monitorsQueryOptions(projectId),
  )
  return {
    monitors: data?.monitors ?? [],
    total: data?.total ?? 0,
    isLoading,
    error,
    refetch,
  }
}

export async function fetchAlert(
  projectId: string,
  alertId: string,
): Promise<Alert> {
  return await sdk.forProject(projectId).alerts.get({ alertId })
}

/**
 * Newest first, a cursor page at a time; `status` narrows to firing or
 * resolved alerts.
 */
export function alertsInfiniteQueryOptions(
  projectId: string | null | undefined,
  filter: { status?: Alert['status']; monitorId?: string } = {},
) {
  return infiniteQueryOptions({
    queryKey: ['alerts', 'project', projectId, filter],
    queryFn: async ({ pageParam }) => {
      const queries = [Query.orderDesc('$createdAt'), Query.limit(PAGE_LIMIT)]
      if (filter.status) queries.push(Query.equal('status', [filter.status]))
      if (filter.monitorId) {
        queries.push(Query.equal('monitorId', [filter.monitorId]))
      }
      if (pageParam) queries.push(Query.cursorAfter(pageParam))
      const response = await sdk.forProject(projectId!).alerts.list({
        queries,
        total: false,
      })
      return { alerts: response.alerts ?? [] }
    },
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (lastPage) =>
      nextCursorAfter(lastPage.alerts, PAGE_LIMIT),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

/** Alerts read per request while measuring uptime. */
const UPTIME_PAGE_LIMIT = 500

/** Pages read at most, so a check that flaps all quarter still loads quickly. */
const UPTIME_MAX_PAGES = 10

/**
 * Every alert an endpoint check had open between `from` and `to`: the ones
 * that started in the period, and the ones from before that were still open
 * when it began. Kept under its own key, not `alerts`, since the feed's
 * mutations rewrite cached alert pages in place.
 */
export function uptimeAlertsQueryOptions(
  projectId: string | null | undefined,
  from: Date,
  to: Date,
) {
  return queryOptions({
    queryKey: [
      'uptime',
      'project',
      projectId,
      from.toISOString(),
      to.toISOString(),
    ],
    queryFn: async (): Promise<Alert[]> => {
      const alerts = sdk.forProject(projectId!).alerts
      const probes = Query.equal(
        'type',
        PROBE_TYPES.map((type) => type.value),
      )
      const start = from.toISOString()

      const started: Alert[] = []
      let cursor: string | undefined
      for (let page = 0; page < UPTIME_MAX_PAGES; page++) {
        const response = await alerts.list({
          queries: [
            probes,
            Query.greaterThanEqual('$createdAt', start),
            Query.lessThan('$createdAt', to.toISOString()),
            Query.orderDesc('$createdAt'),
            Query.limit(UPTIME_PAGE_LIMIT),
            ...(cursor ? [Query.cursorAfter(cursor)] : []),
          ],
          total: false,
        })
        const batch = (response.alerts ?? []) as Alert[]
        started.push(...batch)
        cursor = nextCursorAfter(batch, UPTIME_PAGE_LIMIT)
        if (!cursor) break
      }

      // Begun before the period: resolved inside it, or still open.
      const [resolvedLater, stillOpen] = await Promise.all([
        alerts.list({
          queries: [
            probes,
            Query.lessThan('$createdAt', start),
            Query.greaterThanEqual('resolvedAt', start),
            Query.limit(UPTIME_PAGE_LIMIT),
          ],
          total: false,
        }),
        alerts.list({
          queries: [
            probes,
            Query.lessThan('$createdAt', start),
            Query.equal('status', ['firing']),
            Query.limit(UPTIME_PAGE_LIMIT),
          ],
          total: false,
        }),
      ])

      const byId = new Map<string, Alert>()
      for (const alert of [
        ...started,
        ...((resolvedLater.alerts ?? []) as Alert[]),
        ...((stillOpen.alerts ?? []) as Alert[]),
      ]) {
        byId.set(alert.$id, alert)
      }
      return [...byId.values()]
    },
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    placeholderData: keepPreviousData,
  })
}

/**
 * Acknowledges a firing alert for the team, or undoes that. The feed's cached
 * pages take the alert as the server returns it, so its row updates in place.
 */
export function useUpdateAlert(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      alertId,
      acknowledged,
    }: {
      alertId: string
      acknowledged: boolean
    }) => {
      if (!projectId) throw new Error('Project ID is required')
      return await sdk
        .forProject(projectId)
        .alerts.update({ alertId, acknowledged })
    },
    onSuccess: (alert) => {
      queryClient.setQueriesData<InfiniteData<{ alerts: Alert[] }>>(
        { queryKey: ['alerts', 'project', projectId] },
        (current) =>
          current && {
            ...current,
            pages: current.pages.map((page) => ({
              ...page,
              alerts: page.alerts.map((entry) =>
                entry.$id === alert.$id ? alert : entry,
              ),
            })),
          },
      )
    },
  })
}

/** The value a monitor compares, bucket by bucket, over its chart's range. */
export function alertSeriesQueryOptions(
  projectId: string,
  monitor: {
    metric: AlertMetric
    resourceType: AlertResourceType
    resourceId: string
    window: number
  },
  range?: number,
) {
  const { metric, resourceType, resourceId, window } = monitor
  return queryOptions({
    queryKey: [
      'alert-series',
      projectId,
      metric,
      resourceType,
      resourceId,
      window,
      range ?? null,
    ],
    queryFn: () =>
      fetchAlertSeries(
        projectId,
        { metric, resourceType, resourceId, window },
        Date.now(),
        range,
      ),
    enabled:
      !!projectId &&
      hasSeries(metric) &&
      (resourceType === 'project' || !!resourceId),
    staleTime: 5 * 60 * 1000,
    // Usage storage can answer 503 while ClickHouse is busy; a chart is worth a retry.
    retry: 2,
    refetchOnWindowFocus: false,
  })
}

export function useCreateMonitor(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: MonitorInput | ProbeMonitorInput) => {
      if (!projectId) throw new Error('Project ID is required')
      const monitors = sdk.forProject(projectId).monitors
      const monitorId = ID.unique()
      if (!('params' in input)) {
        return parseMonitor(
          await monitors.createUsageMonitor(
            withSdkEnums({ monitorId, ...input }),
          ),
        )
      }
      switch (input.type) {
        case 'http':
          return parseMonitor(
            await monitors.createHttpMonitor(
              withSdkEnums({ monitorId, ...input.params }),
            ),
          )
        case 'dns':
          return parseMonitor(
            await monitors.createDnsMonitor(
              withSdkEnums({ monitorId, ...input.params }),
            ),
          )
        case 'tcp':
          return parseMonitor(
            await monitors.createTcpMonitor(
              withSdkEnums({ monitorId, ...input.params }),
            ),
          )
        case 'smtp':
          return parseMonitor(
            await monitors.createSmtpMonitor(
              withSdkEnums({ monitorId, ...input.params }),
            ),
          )
      }
    },
    onSuccess: async () => {
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: ['monitors', 'project', projectId],
        }),
        queryClient.invalidateQueries({
          queryKey: ['monitors', 'organization'],
        }),
      ])
    },
  })
}

/** Sends only the fields passed in `changes`. */
export function useUpdateMonitor(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      monitorId,
      type,
      changes,
    }: {
      monitorId: string
      /** Each type is updated through its own endpoint. */
      type: MonitorType
      changes: Partial<MonitorInput> | ProbeMonitorChanges
    }) => {
      if (!projectId) throw new Error('Project ID is required')
      const monitors = sdk.forProject(projectId).monitors
      const params = withSdkEnums({ monitorId, ...changes })
      const updated =
        type === 'http'
          ? monitors.updateHttpMonitor(params)
          : type === 'dns'
            ? monitors.updateDnsMonitor(params)
            : type === 'tcp'
              ? monitors.updateTcpMonitor(params)
              : type === 'smtp'
                ? monitors.updateSmtpMonitor(params)
                : monitors.updateUsageMonitor(params)
      return parseMonitor(await updated)
    },
    // Pausing and resuming flip at once in the list, and roll back if the update fails.
    onMutate: async ({ monitorId, changes }) => {
      if (changes.enabled === undefined) return undefined
      const queryKey = monitorsQueryOptions(projectId).queryKey
      await queryClient.cancelQueries({ queryKey })
      const previous = queryClient.getQueryData(queryKey)
      queryClient.setQueryData(queryKey, (current) =>
        current
          ? {
              ...current,
              monitors: current.monitors.map((monitor) =>
                monitor.$id === monitorId
                  ? { ...monitor, enabled: changes.enabled! }
                  : monitor,
              ),
            }
          : current,
      )
      return { previous }
    },
    onError: (_error, _variables, context) => {
      if (context?.previous) {
        queryClient.setQueryData(
          monitorsQueryOptions(projectId).queryKey,
          context.previous,
        )
      }
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['monitors', 'project', projectId],
      })
    },
  })
}

export function useDeleteMonitor(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (monitorId: string) => {
      if (!projectId) throw new Error('Project ID is required')
      return await sdk.forProject(projectId).monitors.delete({ monitorId })
    },
    onSuccess: async () => {
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: ['monitors', 'project', projectId],
        }),
        // Deleting a monitor resolves its open alert.
        queryClient.invalidateQueries({
          queryKey: ['alerts', 'project', projectId],
        }),
        queryClient.invalidateQueries({
          queryKey: ['monitors', 'organization'],
        }),
      ])
    },
  })
}

/** How many synthetic checks the organization holds across its projects, which its plan counts. */
export function organizationProbeCountQueryOptions(
  organizationId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['monitors', 'organization', organizationId, 'probes'],
    queryFn: async () => {
      const response = await sdk.forConsole.organizations.listMonitors({
        organizationId: organizationId!,
        queries: [
          Query.equal(
            'type',
            PROBE_TYPES.map((type) => type.value),
          ),
          Query.limit(1),
        ],
      })
      return response.total ?? 0
    },
    enabled: !!organizationId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

function organization(organizationId: string | null | undefined) {
  if (!organizationId) throw new Error('Organization ID is required')
  return sdk.forConsole.organization(organizationId)
}

async function collectPages<T extends { $id: string }>(
  fetchPage: (queries: string[]) => Promise<T[]>,
): Promise<T[]> {
  const items: T[] = []
  let cursor: string | undefined
  do {
    const queries = [Query.limit(PAGE_LIMIT)]
    if (cursor) queries.push(Query.cursorAfter(cursor))
    const page = await fetchPage(queries)
    items.push(...page)
    cursor = nextCursorAfter(page, PAGE_LIMIT)
  } while (cursor)
  return items
}

/** An organization's escalations, by name. */
export function escalationsQueryOptions(
  organizationId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['escalations', organizationId],
    queryFn: () =>
      collectPages(async (queries) => {
        const response = await organization(organizationId).listEscalations({
          queries: [Query.orderAsc('name'), ...queries],
          total: false,
        })
        return response.escalations
      }),
    enabled: !!organizationId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
  })
}

export function useEscalations(organizationId: string | null | undefined) {
  const { data, isLoading, error, refetch } = useQuery(
    escalationsQueryOptions(organizationId),
  )
  return { escalations: data ?? [], isLoading, error, refetch }
}

export function useCreateEscalation(organizationId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (input: EscalationInput) =>
      organization(organizationId).createEscalation({
        escalationId: ID.unique(),
        ...input,
      }),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['escalations', organizationId],
      })
    },
  })
}

/** Sends only the fields passed in `changes`. */
export function useUpdateEscalation(organizationId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: ({
      escalationId,
      changes,
    }: {
      escalationId: string
      changes: Partial<EscalationInput>
    }) =>
      organization(organizationId).updateEscalation({
        escalationId,
        ...changes,
      }),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['escalations', organizationId],
      })
    },
  })
}

/** Refused with `escalation_in_use` while a monitor uses the escalation. */
export function useDeleteEscalation(organizationId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (escalationId: string) =>
      organization(organizationId).deleteEscalation({ escalationId }),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['escalations', organizationId],
      })
    },
  })
}

/**
 * The confirmed members an escalation step can name, and how a step names
 * one: a member who left reads as their user ID.
 */
export function useEscalationMembers(
  organizationId: string | null | undefined,
) {
  const { data, isLoading } = useQuery({
    queryKey: ['escalation-members', organizationId],
    enabled: !!organizationId,
    staleTime: DEFAULT_STALE_TIME,
    queryFn: () =>
      collectPages(async (queries) => {
        const response = await sdk.forConsole.teams.listMemberships({
          teamId: organizationId!,
          queries,
          total: false,
        })
        return response.memberships
      }),
  })
  const members = useMemo(
    () =>
      (data ?? [])
        .filter((member) => member.confirm && member.userId)
        .map((member) => ({
          userId: member.userId,
          name: member.userName || member.userEmail,
          email: member.userEmail,
          roles: member.roles,
        })),
    [data],
  )
  const memberName = useCallback(
    (userId: string) =>
      members.find((member) => member.userId === userId)?.name ?? userId,
    [members],
  )
  return { members, memberName, isLoading }
}

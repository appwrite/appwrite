import { queryOptions, useQuery } from '@tanstack/react-query'
import { sdk } from '@/lib/appwrite/sdk'
import { DEFAULT_STALE_TIME } from './constants'

type NativeDedicatedEngine = 'postgresql' | 'mysql'

export function dedicatedDatabaseStatusQueryOptions(
  projectId: string,
  databaseId: string,
  engine: NativeDedicatedEngine,
) {
  return queryOptions({
    queryKey: ['dedicated-database-status', engine, projectId, databaseId],
    queryFn: () => {
      const projectSdk = sdk.forProject(projectId)
      return engine === 'postgresql'
        ? projectSdk.postgresql.getStatus({ databaseId })
        : projectSdk.mysql.getStatus({ databaseId })
    },
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    meta: { skipInitialLoader: true },
  })
}

/** The live probe of a native dedicated database: health and connection counts. */
export function useDedicatedDatabaseStatus(
  projectId: string,
  databaseId: string,
  engine: NativeDedicatedEngine,
  enabled = true,
) {
  return useQuery({
    ...dedicatedDatabaseStatusQueryOptions(projectId, databaseId, engine),
    enabled: enabled && !!projectId && !!databaseId,
  })
}

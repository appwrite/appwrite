import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { dedicatedEngineService } from '@/lib/databases/dedicated-engine'
import { requireOperationalDatabase } from '@/lib/databases/dedicated-database-write-lock'
import {
  DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS,
  databaseBranchesRefetchInterval,
  hasCreatingDatabaseBranches,
} from '@/lib/databases/database-branches'
import type { NativeDedicatedEngine } from '@/lib/databases/native-dedicated-engine'

export type CreateDatabaseBranchInput = {
  name: string
  ttl: number | null
}

export function databaseBranchesQueryKey(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: NativeDedicatedEngine,
) {
  return [
    'dedicated-database-branches',
    'project',
    projectId,
    databaseId,
    engine,
  ] as const
}

export async function fetchDatabaseBranches(
  projectId: string,
  databaseId: string,
  engine: NativeDedicatedEngine,
): Promise<Models.DedicatedDatabaseBranchList> {
  return dedicatedEngineService(sdk.forProject(projectId), engine).listBranches(
    { databaseId },
  )
}

export function databaseBranchesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: NativeDedicatedEngine,
  polling: boolean = false,
) {
  return queryOptions({
    queryKey: databaseBranchesQueryKey(projectId, databaseId, engine),
    queryFn: () => fetchDatabaseBranches(projectId!, databaseId!, engine),
    enabled: !!projectId && !!databaseId,
    staleTime: DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS,
    retry: false,
    refetchOnMount: true,
    refetchOnWindowFocus: true,
    refetchOnReconnect: true,
    refetchInterval: (query) =>
      databaseBranchesRefetchInterval(
        polling ||
          hasCreatingDatabaseBranches(query.state.data?.branches ?? []),
      ),
    refetchIntervalInBackground: false,
    gcTime: projectId && databaseId ? 5 * 60 * 1_000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

export function useDatabaseBranches(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: NativeDedicatedEngine,
  polling: boolean = false,
) {
  const query = useQuery(
    databaseBranchesQueryOptions(projectId, databaseId, engine, polling),
  )
  return {
    ...query,
    branches: query.data?.branches ?? [],
  }
}

export function useCreateDatabaseBranch(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: NativeDedicatedEngine,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ name, ttl }: CreateDatabaseBranchInput) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return dedicatedEngineService(
        sdk.forProject(projectId!),
        engine,
      ).createBranch({
        databaseId: databaseId!,
        branchId: name,
        ...(ttl === null ? {} : { ttl }),
      })
    },
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: databaseBranchesQueryKey(projectId, databaseId, engine),
      }),
  })
}

export function useDeleteDatabaseBranch(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: NativeDedicatedEngine,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (branchId: string) =>
      dedicatedEngineService(sdk.forProject(projectId!), engine).deleteBranch({
        databaseId: databaseId!,
        branchId,
      }),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: databaseBranchesQueryKey(projectId, databaseId, engine),
      }),
  })
}

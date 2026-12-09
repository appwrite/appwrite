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
  DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS,
  type DatabaseBranchEngine,
} from '@/lib/databases/database-branches'
import { DEFAULT_STALE_TIME } from './constants'

export type CreateDatabaseBranchInput = {
  name: string
  ttl: number | null
}

export function databaseBranchesQueryKey(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: DatabaseBranchEngine,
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
  engine: DatabaseBranchEngine,
): Promise<Models.DedicatedDatabaseBranchList> {
  return dedicatedEngineService(sdk.forProject(projectId), engine).listBranches(
    { databaseId },
  )
}

export function databaseBranchesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine: DatabaseBranchEngine,
  polling: boolean = false,
) {
  return queryOptions({
    queryKey: databaseBranchesQueryKey(projectId, databaseId, engine),
    queryFn: () => fetchDatabaseBranches(projectId!, databaseId!, engine),
    enabled: !!projectId && !!databaseId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    refetchInterval: polling ? DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS : false,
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
  engine: DatabaseBranchEngine,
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
  engine: DatabaseBranchEngine,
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
  engine: DatabaseBranchEngine,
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

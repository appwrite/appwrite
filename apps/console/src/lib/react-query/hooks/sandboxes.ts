/**
 * React Query hooks for Sandboxes
 *
 * Handles the project's sandboxes and the files and processes inside one.
 */

import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import { Query } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import type {
  Sandbox,
  SandboxFileList,
  SandboxList,
  SandboxPortList,
  SandboxStatus,
} from '@/lib/appwrite/sandboxes'
import { DEFAULT_STALE_TIME } from './constants'

/** A sandbox is claimed from a warm pool or created cold, and saves its files when it stops, so poll until it settles. */
const SANDBOX_POLL_INTERVAL = 3 * 1000

export function isSandboxSettling(sandbox: Pick<Sandbox, 'status'>): boolean {
  return (
    sandbox.status === 'creating' ||
    sandbox.status === 'starting' ||
    sandbox.status === 'stopping' ||
    sandbox.status === 'deleting'
  )
}

/** Status filters of the sandboxes list; each matches a set of statuses. */
export type SandboxFilter = 'all' | 'running' | 'stopped' | 'failed'

const SANDBOX_FILTER_STATUSES: Record<SandboxFilter, SandboxStatus[]> = {
  all: [],
  running: ['creating', 'starting', 'ready'],
  stopped: ['stopping', 'stopped'],
  failed: ['failed'],
}

// ============================================================================
// QUERY FUNCTIONS
// ============================================================================

/** Query function to fetch a page of sandboxes, newest first. */
export async function fetchSandboxes(
  projectId: string,
  page: number,
  limit: number,
  filter: SandboxFilter = 'all',
): Promise<SandboxList> {
  if (!projectId) {
    return { sandboxes: [], total: 0 }
  }

  const statuses = SANDBOX_FILTER_STATUSES[filter]
  return await sdk.forProject(projectId).sandboxes.list({
    queries: [
      ...(statuses.length > 0 ? [Query.equal('status', statuses)] : []),
      Query.orderDesc('$createdAt'),
      Query.limit(limit),
      Query.offset(page * limit),
    ],
  })
}

export async function fetchSandbox(
  projectId: string,
  sandboxId: string,
): Promise<Sandbox> {
  if (!projectId || !sandboxId) {
    throw new Error('Project ID and Sandbox ID are required')
  }
  return await sdk.forProject(projectId).sandboxes.get({ sandboxId })
}

export async function fetchSandboxFiles(
  projectId: string,
  sandboxId: string,
  path: string,
): Promise<SandboxFileList> {
  return await sdk
    .forProject(projectId)
    .sandboxes.listFiles({ sandboxId, path })
}

export async function fetchSandboxPorts(
  projectId: string,
  sandboxId: string,
): Promise<SandboxPortList> {
  return await sdk.forProject(projectId).sandboxes.listPorts({ sandboxId })
}

// ============================================================================
// QUERY OPTIONS
// ============================================================================

export function sandboxesQueryOptions(
  projectId: string | null | undefined,
  page: number,
  limit: number,
  filter: SandboxFilter = 'all',
) {
  return queryOptions({
    queryKey: ['sandboxes', 'project', projectId, page, limit, filter],
    queryFn: () => fetchSandboxes(projectId!, page, limit, filter),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    refetchInterval: (query) =>
      query.state.data?.sandboxes.some(isSandboxSettling)
        ? SANDBOX_POLL_INTERVAL
        : false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function sandboxQueryOptions(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['sandbox', 'project', projectId, sandboxId],
    queryFn: () => fetchSandbox(projectId!, sandboxId!),
    enabled: !!projectId && !!sandboxId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchInterval: (query) =>
      query.state.data && isSandboxSettling(query.state.data)
        ? SANDBOX_POLL_INTERVAL
        : false,
  })
}

export function sandboxFilesQueryOptions(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
  path: string,
) {
  return queryOptions({
    queryKey: ['sandbox-files', 'project', projectId, sandboxId, path],
    queryFn: () => fetchSandboxFiles(projectId!, sandboxId!, path),
    enabled: !!projectId && !!sandboxId,
    retry: false,
    refetchOnWindowFocus: false,
    placeholderData: keepPreviousData,
  })
}

/** Ports are read from the sandbox on every call, so poll to show servers as they start and stop. */
const SANDBOX_PORTS_POLL_INTERVAL = 5 * 1000

export function sandboxPortsQueryOptions(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['sandbox-ports', 'project', projectId, sandboxId],
    // Listing ports runs a command, which starts a stopped sandbox. Its idle
    // timeout can stop it between polls, so read its status first and list
    // only while it is ready. The status read also updates the page, which
    // then stops polling.
    queryFn: async ({ client }): Promise<SandboxPortList> => {
      const sandbox = await fetchSandbox(projectId!, sandboxId!)
      client.setQueryData(
        sandboxQueryOptions(projectId, sandboxId).queryKey,
        sandbox,
      )
      if (sandbox.status !== 'ready') return { total: 0, ports: [] }
      return fetchSandboxPorts(projectId!, sandboxId!)
    },
    enabled: !!projectId && !!sandboxId,
    retry: false,
    refetchOnWindowFocus: false,
    placeholderData: keepPreviousData,
    refetchInterval: SANDBOX_PORTS_POLL_INTERVAL,
  })
}

// ============================================================================
// HOOKS
// ============================================================================

export function useSandboxes(
  projectId: string | null | undefined,
  page: number,
  limit: number,
  filter: SandboxFilter = 'all',
) {
  const { data, isLoading, isFetching, error } = useQuery(
    sandboxesQueryOptions(projectId, page, limit, filter),
  )

  return {
    sandboxes: data?.sandboxes ?? [],
    total: data?.total ?? 0,
    isLoading,
    isFetching,
    error,
  }
}

export function useSandbox(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  const { data, isLoading, error } = useQuery(
    sandboxQueryOptions(projectId, sandboxId),
  )

  return { sandbox: data, isLoading, error }
}

export function useSandboxFiles(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
  path: string,
  enabled = true,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery({
    ...sandboxFilesQueryOptions(projectId, sandboxId, path),
    enabled: enabled && !!projectId && !!sandboxId,
  })

  return {
    files: data?.files ?? [],
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

export function useSandboxPorts(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    sandboxPortsQueryOptions(projectId, sandboxId),
  )
  // 409 means another command was running in the sandbox: keep the last list
  // and let the next poll read it again instead of flashing an error. With no
  // list yet, stay loading rather than claim that nothing listens.
  const busy = (error as { code?: number } | null)?.code === 409

  return {
    ports: data?.ports ?? [],
    isLoading: isLoading || (busy && !data),
    isFetching,
    error: busy ? null : error,
    refetch,
  }
}

// ============================================================================
// MUTATIONS
// ============================================================================

export function useCreateSandbox(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (params: {
      sandboxId: string
      specification?: string
      idleTimeout?: number
      variables?: Record<string, string>
    }) => sdk.forProject(projectId!).sandboxes.create(params),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['sandboxes', 'project', projectId],
      })
    },
  })
}

/** Stop a sandbox (`stopped`) or start it again (`ready`). */
export function useUpdateSandboxStatus(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (params: { sandboxId: string; status: 'stopped' | 'ready' }) =>
      sdk.forProject(projectId!).sandboxes.updateStatus(params),
    onSuccess: async (sandbox) => {
      queryClient.setQueryData(
        ['sandbox', 'project', projectId, sandbox.$id],
        sandbox,
      )
      await queryClient.refetchQueries({
        queryKey: ['sandboxes', 'project', projectId],
        type: 'all',
      })
    },
  })
}

/** Fork a ready or stopped sandbox into a new one that starts from its files. */
export function useForkSandbox(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (params: { sandboxId: string; forkId: string }) =>
      sdk.forProject(projectId!).sandboxes.createFork(params),
    onSuccess: async (fork) => {
      queryClient.setQueryData(
        ['sandbox', 'project', projectId, fork.$id],
        fork,
      )
      await queryClient.refetchQueries({
        queryKey: ['sandboxes', 'project', projectId],
        type: 'all',
      })
    },
  })
}

export function useDeleteSandbox(projectId: string | null | undefined) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (sandboxId: string) =>
      sdk.forProject(projectId!).sandboxes.delete({ sandboxId }),
    onSuccess: async (_, sandboxId) => {
      queryClient.removeQueries({
        queryKey: ['sandbox', 'project', projectId, sandboxId],
      })
      // The list is unmounted while a detail page deletes, and it opts out of refetch on mount:
      // refetch inactive pages too, or returning to the list shows the deleted sandbox.
      await queryClient.refetchQueries({
        queryKey: ['sandboxes', 'project', projectId],
        type: 'all',
      })
    },
  })
}

/** Make a port public (`exposed`) or private again. */
export function useUpdateSandboxPort(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (params: { port: number; exposed: boolean }) => {
      const sandboxes = sdk.forProject(projectId!).sandboxes
      if (params.exposed) {
        await sandboxes.createPort({ sandboxId: sandboxId!, port: params.port })
      } else {
        await sandboxes.deletePort({ sandboxId: sandboxId!, port: params.port })
      }
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['sandbox-ports', 'project', projectId, sandboxId],
      })
    },
  })
}

export function useUploadSandboxFile(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (params: { path: string; file: File }) =>
      sdk
        .forProject(projectId!)
        .sandboxes.createFile({ sandboxId: sandboxId!, ...params }),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['sandbox-files', 'project', projectId, sandboxId],
      })
    },
  })
}

export function useDeleteSandboxFile(
  projectId: string | null | undefined,
  sandboxId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (path: string) =>
      sdk
        .forProject(projectId!)
        .sandboxes.deleteFile({ sandboxId: sandboxId!, path }),
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['sandbox-files', 'project', projectId, sandboxId],
      })
    },
  })
}

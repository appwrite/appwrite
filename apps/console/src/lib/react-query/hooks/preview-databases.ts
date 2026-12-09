import { useMemo } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { sdk } from '@/lib/appwrite/sdk'
import { listPreviewDatabaseOptions } from '@/lib/databases/preview-database'
import { useProjectDedicatedDatabases } from './databases'
import { projectFunctionQueryOptions } from './functions'
import { siteQueryOptions } from './sites'

export function usePreviewDatabaseOptions(
  projectId: string | null | undefined,
  selectedId: string,
) {
  const { databases, isLoading, error } =
    useProjectDedicatedDatabases(projectId)
  const options = useMemo(
    () => listPreviewDatabaseOptions(databases, selectedId),
    [databases, selectedId],
  )
  return { options, isLoading, error }
}

export function useUpdateSitePreviewDatabase(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (databaseId: string) => {
      if (!projectId || !siteId) {
        throw new Error('Project ID and Site ID are required')
      }
      return await sdk
        .forProject(projectId)
        .sites.updatePreviewDatabase({ siteId, databaseId })
    },
    onSuccess: async (site) => {
      queryClient.setQueryData(
        siteQueryOptions(projectId, siteId).queryKey,
        site,
      )
      await queryClient.invalidateQueries({
        queryKey: ['sites', 'project', projectId],
      })
    },
  })
}

export function useUpdateFunctionPreviewDatabase(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (databaseId: string) => {
      if (!projectId || !functionId) {
        throw new Error('Project ID and Function ID are required')
      }
      return await sdk
        .forProject(projectId)
        .functions.updatePreviewDatabase({ functionId, databaseId })
    },
    onSuccess: async (resource) => {
      queryClient.setQueryData(
        projectFunctionQueryOptions(projectId, functionId).queryKey,
        resource,
      )
      await queryClient.invalidateQueries({
        queryKey: ['functions', 'project', projectId],
      })
    },
  })
}

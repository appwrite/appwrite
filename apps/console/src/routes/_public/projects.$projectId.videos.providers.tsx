import { createFileRoute, redirect } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/videos/providers/View'
import { canAccessVideoDrmProviders } from '@/lib/console-rbac-loader'
import {
  projectQueryOptions,
  videoDrmProvidersQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/videos/providers',
)({
  head: () => ({ meta: [{ title: pageTitle('DRM providers', 'Videos') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context

    const canAccess = await canAccessVideoDrmProviders(queryClient, projectId)
    if (!canAccess) {
      throw redirect({
        to: '/projects/$projectId/videos',
        params: { projectId },
        replace: true,
      })
    }

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    // The page renders its own error state with a retry.
    await queryClient
      .ensureQueryData(videoDrmProvidersQueryOptions(projectId))
      .catch(() => null)
  },
  component: View,
})

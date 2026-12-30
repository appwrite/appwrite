import { createFileRoute, Outlet, redirect } from '@tanstack/react-router'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { projectQueryOptions } from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/projects/$projectId/errors')({
  head: () => ({ meta: [{ title: pageTitle('Errors') }] }),
  beforeLoad: ({ params }) => {
    if (!getActiveProfileFeatures().errors) {
      throw redirect({
        to: '/projects/$projectId',
        params: { projectId: params.projectId },
        replace: true,
      })
    }
  },
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    // Region must be cached before the project-scoped errors calls.
    await context.queryClient.ensureQueryData(
      projectQueryOptions(params.projectId),
    )
  },
  component: Outlet,
})

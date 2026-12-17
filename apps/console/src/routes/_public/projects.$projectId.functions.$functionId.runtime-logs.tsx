import { createFileRoute, redirect } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/functions/RuntimeLogs'
import {
  functionDeploymentsQueryOptions,
  projectQueryOptions,
  projectFunctionQueryOptions,
} from '@/lib/react-query/hooks'
import { isCloudProfile, isFeatureEnabled } from '@/lib/console-profiles'
import {
  prefetchRuntimeLogs,
  RUNTIME_LOGS_DEPLOYMENTS_LIMIT,
} from '@/lib/react-query/hooks/runtime-logs'
import {
  isDefaultRuntimeLogFilters,
  runtimeLogFiltersFromSearch,
  runtimeLogsFilter,
  runtimeLogsSearchSchema,
} from '@/lib/runtime-log-filters'
import { pageTitle } from '@/lib/utils/page-title'

// The deployment and the viewer's filters live in the URL
const searchSchema = runtimeLogsSearchSchema.extend({
  deploymentId: z.string().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/functions/$functionId/runtime-logs',
)({
  validateSearch: searchSchema,
  beforeLoad: ({ params }) => {
    // Cloud only: self-hosted doesn't serve `/v1/logs`, even with the flag on.
    if (!isCloudProfile() || !isFeatureEnabled('runtimeLogs')) {
      throw redirect({
        to: '/projects/$projectId/functions/$functionId',
        params,
        replace: true,
      })
    }
  },
  loader: async ({ params, context, location }) => {
    // Only run on client side (SDK requires browser environment)
    if (typeof window === 'undefined') {
      return
    }

    const { projectId, functionId } = params
    const { queryClient } = context

    // Fetch project first so setProjectRegion runs and project-scoped calls use the correct regional endpoint
    await queryClient.ensureQueryData(projectQueryOptions(projectId))

    // The function and its deployments name the deployment the tab opens on
    const [fn, deployments] = await Promise.all([
      queryClient.ensureQueryData(
        projectFunctionQueryOptions(projectId, functionId),
      ),
      queryClient
        .ensureQueryData(
          functionDeploymentsQueryOptions(
            projectId,
            functionId,
            0,
            RUNTIME_LOGS_DEPLOYMENTS_LIMIT,
          ),
        )
        .catch(() => undefined),
    ])

    // Its first page and chart, so the tab paints complete. Search is read
    // here rather than through loaderDeps, so a filter change doesn't hold
    // the tab on the loader.
    const search = searchSchema.parse(location.search)
    const filters = runtimeLogFiltersFromSearch(search)
    const deploymentId =
      search.deploymentId ||
      fn?.deploymentId ||
      deployments?.deployments[0]?.$id
    await prefetchRuntimeLogs(
      queryClient,
      projectId,
      'functions',
      functionId,
      runtimeLogsFilter('functions', filters, deploymentId),
      isDefaultRuntimeLogFilters(filters),
    )
    return { function: fn }
  },
  head: ({ loaderData }) => ({
    meta: [
      {
        title: pageTitle(loaderData?.function?.name ?? 'Function', 'Functions'),
      },
    ],
  }),
  component: View,
})

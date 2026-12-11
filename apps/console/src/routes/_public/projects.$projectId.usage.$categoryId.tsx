import { createFileRoute, redirect } from '@tanstack/react-router'
import { UsageCategoryView } from '@/components/pages/projects/$projectId/usage/CategoryView'
import { useUsageFilters } from '@/components/pages/projects/$projectId/usage/usage-filters-context'
import { pageTitle } from '@/lib/utils/page-title'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import {
  organizationPlanQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import {
  getDefaultUsageCategoryId,
  isValidUsageCategoryId,
  planSupportsAI,
} from '@/components/pages/projects/$projectId/usage/usage-nav-config'

export const Route = createFileRoute(
  '/_public/projects/$projectId/usage/$categoryId',
)({
  validateSearch: listSearchSchema,
  beforeLoad: ({ params }) => {
    if (!isValidUsageCategoryId(params.categoryId)) {
      throw redirectToDefaultCategory(params.projectId)
    }
  },
  loader: async ({ params, context }) => {
    const { projectId, categoryId } = params
    if (categoryId !== 'ai') return
    // The AI page opens only for a plan with the AI service; see
    // `planSupportsAI`. The project layout has already loaded the project.
    const { queryClient } = context
    const plan = await queryClient
      .ensureQueryData(projectQueryOptions(projectId))
      .then((project) =>
        queryClient.ensureQueryData(
          organizationPlanQueryOptions(project.teamId),
        ),
      )
      .catch(() => null)
    if (!planSupportsAI(plan)) {
      throw redirectToDefaultCategory(projectId)
    }
  },
  head: () => ({ meta: [{ title: pageTitle('Usage') }] }),
  component: UsageCategoryPage,
})

function redirectToDefaultCategory(projectId: string) {
  return redirect({
    to: '/projects/$projectId/usage/$categoryId',
    params: { projectId, categoryId: getDefaultUsageCategoryId() },
    replace: true,
  })
}

function UsageCategoryPage() {
  const { projectId, categoryId } = Route.useParams()
  const { plan, dateRange, chartInterval } = useUsageFilters()

  return (
    <UsageCategoryView
      projectId={projectId}
      categoryId={categoryId}
      plan={plan}
      dateRange={dateRange}
      chartInterval={chartInterval}
    />
  )
}

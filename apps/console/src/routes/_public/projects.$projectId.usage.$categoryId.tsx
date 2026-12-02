import { createFileRoute, redirect } from '@tanstack/react-router'
import { UsageCategoryView } from '@/components/pages/projects/$projectId/usage/CategoryView'
import { useUsageFilters } from '@/components/pages/projects/$projectId/usage/usage-filters-context'
import { pageTitle } from '@/lib/utils/page-title'
import { listSearchSchema } from '@/lib/table-filters'
import {
  organizationPlanQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import {
  getDefaultUsageCategoryId,
  isValidUsageCategory,
  planSupportsAI,
} from '@/components/pages/projects/$projectId/usage/usage-nav'

export const Route = createFileRoute(
  '/_public/projects/$projectId/usage/$categoryId',
)({
  validateSearch: listSearchSchema,
  beforeLoad: async ({ params, context }) => {
    const { projectId, categoryId } = params
    let valid = isValidUsageCategory(categoryId)
    if (valid && categoryId === 'ai') {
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
      valid = planSupportsAI(plan)
    }
    if (!valid) {
      throw redirect({
        to: '/projects/$projectId/usage/$categoryId',
        params: {
          projectId,
          categoryId: getDefaultUsageCategoryId(),
        },
        replace: true,
      })
    }
  },
  head: () => ({ meta: [{ title: pageTitle('Usage') }] }),
  component: UsageCategoryPage,
})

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

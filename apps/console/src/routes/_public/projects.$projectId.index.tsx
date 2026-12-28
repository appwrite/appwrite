import { createFileRoute, redirect } from '@tanstack/react-router'

export const Route = createFileRoute('/_public/projects/$projectId/')({
  loader: ({ params, context }) => {
    if (typeof window === 'undefined') return undefined

    const { projectId } = params
    if (!projectId) return undefined

    // Keep root mounted so budget/plan/block curtains can render without looping
    // through nested `/overview` redirects in the project layout.
    if (
      context.budgetLimitReached ||
      context.planUsageLimitReached ||
      context.projectBlocked
    ) {
      return undefined
    }

    throw redirect({
      to: '/projects/$projectId/overview',
      params: { projectId },
      replace: true,
    })
  },
  component: ProjectRootRedirect,
})

function ProjectRootRedirect() {
  return null
}

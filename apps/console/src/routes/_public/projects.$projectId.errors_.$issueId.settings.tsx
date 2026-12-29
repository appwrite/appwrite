import { createFileRoute, redirect } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/errors/$issueId/settings/View'
import { canAccessIssueSettings } from '@/lib/console-rbac-loader'

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors_/$issueId/settings',
)({
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    // Members who cannot change issues see the issue, not its settings.
    if (
      !(await canAccessIssueSettings(context.queryClient, params.projectId))
    ) {
      throw redirect({
        to: '/projects/$projectId/errors/$issueId',
        params,
        replace: true,
      })
    }
  },
  component: IssueSettingsPage,
})

function IssueSettingsPage() {
  const { projectId, issueId } = Route.useParams()
  return <View projectId={projectId} issueId={issueId} />
}

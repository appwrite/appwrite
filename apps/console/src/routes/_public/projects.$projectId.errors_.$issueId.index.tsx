import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/errors/$issueId/View'

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors_/$issueId/',
)({
  component: IssueOverviewPage,
})

function IssueOverviewPage() {
  const { projectId, issueId } = Route.useParams()
  return <View projectId={projectId} issueId={issueId} />
}

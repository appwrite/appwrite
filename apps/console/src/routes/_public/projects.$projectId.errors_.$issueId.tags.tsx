import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/errors/$issueId/tags/View'

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors_/$issueId/tags',
)({
  component: IssueTagsPage,
})

function IssueTagsPage() {
  const { projectId, issueId } = Route.useParams()
  return <View projectId={projectId} issueId={issueId} />
}

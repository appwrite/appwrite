import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/errors/$issueId/events/View'
import { ERRORS_DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks'

const searchSchema = z.object({
  page: z.coerce.number().int().min(1).optional().catch(undefined),
  limit: z.coerce.number().int().min(1).max(100).optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors_/$issueId/events',
)({
  validateSearch: searchSchema,
  component: IssueEventsPage,
})

function IssueEventsPage() {
  const { projectId, issueId } = Route.useParams()
  const { page = 1, limit = ERRORS_DEFAULT_PAGE_SIZE } = Route.useSearch()
  const navigate = useNavigate()
  const go = (search: { page?: number; limit?: number }) =>
    void navigate({
      to: '/projects/$projectId/errors/$issueId/events',
      params: { projectId, issueId },
      search,
      replace: true,
    })

  return (
    <View
      projectId={projectId}
      issueId={issueId}
      page={page}
      limit={limit}
      onPageChange={(next) => go({ page: next, limit })}
      onPageSizeChange={(next) => go({ page: 1, limit: next })}
    />
  )
}

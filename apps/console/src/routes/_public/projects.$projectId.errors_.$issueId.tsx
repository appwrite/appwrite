import { createFileRoute, redirect } from '@tanstack/react-router'
import { IssueLayout } from '@/components/pages/projects/$projectId/errors/$issueId/Layout'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { issueQueryOptions, projectQueryOptions } from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors_/$issueId',
)({
  head: ({ loaderData }) => ({
    meta: [
      {
        title: pageTitle(
          (loaderData as { title?: string } | undefined)?.title ?? 'Issue',
          'Errors',
        ),
      },
    ],
  }),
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
    await context.queryClient.ensureQueryData(
      projectQueryOptions(params.projectId),
    )
    // A missing issue renders the not-found state instead of failing the route.
    const issue = await context.queryClient
      .ensureQueryData(issueQueryOptions(params.projectId, params.issueId))
      .catch(() => undefined)
    return { title: issue?.title }
  },
  component: IssueLayoutPage,
})

function IssueLayoutPage() {
  const { projectId, issueId } = Route.useParams()
  return <IssueLayout projectId={projectId} issueId={issueId} />
}

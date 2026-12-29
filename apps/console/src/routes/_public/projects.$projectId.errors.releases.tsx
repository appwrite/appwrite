import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/errors/releases/View'
import {
  ERRORS_DEFAULT_PAGE_SIZE,
  releasesQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

const searchSchema = z.object({
  page: z.coerce.number().int().min(1).optional().catch(undefined),
  limit: z.coerce.number().int().min(1).max(100).optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/errors/releases',
)({
  validateSearch: searchSchema,
  head: () => ({ meta: [{ title: pageTitle('Releases', 'Errors') }] }),
  loaderDeps: ({ search }) => search,
  loader: async ({ params, context, deps }) => {
    if (typeof window === 'undefined') return
    const limit = deps.limit ?? ERRORS_DEFAULT_PAGE_SIZE
    await context.queryClient
      .ensureQueryData(
        releasesQueryOptions(params.projectId, (deps.page ?? 1) - 1, limit),
      )
      .catch(() => undefined)
  },
  component: ReleasesPage,
})

function ReleasesPage() {
  const { projectId } = Route.useParams()
  const { page = 1, limit = ERRORS_DEFAULT_PAGE_SIZE } = Route.useSearch()
  const navigate = useNavigate()
  const go = (search: { page?: number; limit?: number }) =>
    void navigate({
      to: '/projects/$projectId/errors/releases',
      params: { projectId },
      search,
      replace: true,
    })

  return (
    <View
      projectId={projectId}
      page={page}
      limit={limit}
      onPageChange={(next) => go({ page: next, limit })}
      onPageSizeChange={(next) => go({ page: 1, limit: next })}
    />
  )
}

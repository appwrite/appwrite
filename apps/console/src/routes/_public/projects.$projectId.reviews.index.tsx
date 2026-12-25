import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/reviews/View'
import {
  projectQueryOptions,
  reviewRepositoriesQueryOptions,
  reviewsQueryOptions,
  reviewStatusCountsQueryOptions,
} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import { queryParamToMap } from '@/lib/table-filters/url'
import { pageTitle } from '@/lib/utils/page-title'

const searchSchema = listSearchSchema.pick({ page: true, query: true })

export const Route = createFileRoute('/_public/projects/$projectId/reviews/')({
  head: () => ({ meta: [{ title: pageTitle('Review') }] }),
  validateSearch: searchSchema,
  loaderDeps: ({ search }) => ({ page: search.page, query: search.query }),
  loader: async ({ params, context, deps }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    // The same page and filters the view asks for, so it opens on cached data.
    const filters = queryParamToMap(deps.query ?? null)
    const filterQueries =
      filters.size > 0 ? Array.from(filters.values()) : undefined
    // The status tabs count within every filter but the status one.
    const otherQueries = Array.from(filters.entries())
      .filter(([key]) => key.c !== 'status')
      .map(([, query]) => query)
    // Repositories decide the empty state, so both load before the page.
    await Promise.all([
      queryClient.ensureQueryData(
        reviewsQueryOptions(
          projectId,
          (deps.page ?? 1) - 1,
          DEFAULT_PAGE_SIZE,
          filterQueries,
        ),
      ),
      queryClient.ensureQueryData(reviewRepositoriesQueryOptions(projectId)),
      queryClient
        .ensureQueryData(
          reviewStatusCountsQueryOptions(
            projectId,
            otherQueries.length > 0 ? otherQueries : undefined,
          ),
        )
        .catch(() => undefined),
    ])
  },
  component: ReviewsIndexPage,
})

function ReviewsIndexPage() {
  const { projectId } = Route.useParams()
  return <View key={`reviews-${projectId}`} />
}

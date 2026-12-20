import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/distribution/$appId/listings/View'
import {
  DEFAULT_PAGE_SIZE,
  distributionListingsQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/distribution/$appId/listings/',
)({
  head: () => ({ meta: [{ title: pageTitle('Listings', 'Distribution') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return undefined
    const { projectId, appId } = params
    try {
      await context.queryClient.ensureQueryData(
        distributionListingsQueryOptions(
          projectId,
          appId,
          0,
          DEFAULT_PAGE_SIZE,
        ),
      )
    } catch (error) {
      console.warn('Failed to load distribution listings:', error)
    }
    return undefined
  },
  component: ListingsPage,
})

function ListingsPage() {
  const { appId } = Route.useParams()
  return <View key={`distribution-app-${appId}-listings`} />
}

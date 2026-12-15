import { createFileRoute } from '@tanstack/react-router'
import {
  View,
  type ListingInitialData,
} from '@/components/pages/projects/$projectId/distribution/$appId/listings/$listingId/View'
import { platformLabel } from '@/components/pages/projects/$projectId/distribution/_components/platform'
import { distributionListingQueryOptions } from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/distribution/$appId/listings/$listingId',
)({
  head: ({ loaderData }) => ({
    meta: [{ title: pageTitle(listingName(loaderData), 'Distribution') }],
  }),
  loader: async ({
    params,
    context,
  }): Promise<ListingInitialData | undefined> => {
    if (typeof window === 'undefined') return undefined
    const { projectId, appId, listingId } = params
    try {
      const listing = await context.queryClient.ensureQueryData(
        distributionListingQueryOptions(projectId, appId, listingId),
      )
      return { listing }
    } catch (error) {
      console.warn('Failed to load the distribution listing:', error)
      return undefined
    }
  },
  component: ListingPage,
})

function ListingPage() {
  const { listingId } = Route.useParams()
  const loaderData = Route.useLoaderData()
  return (
    <View key={`distribution-listing-${listingId}`} initialData={loaderData} />
  )
}

function listingName(loaderData: ListingInitialData | undefined): string {
  if (!loaderData) return 'Listing'
  const { listing } = loaderData
  return `${platformLabel(listing.platform)} ${listing.locale}`
}

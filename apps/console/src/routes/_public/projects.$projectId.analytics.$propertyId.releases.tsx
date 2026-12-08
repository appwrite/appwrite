import { AnalyticsPropertyType, type Models } from '@appwrite.io/console'
import { createFileRoute, redirect, useNavigate } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/analytics/$propertyId/View'
import { pageTitle } from '@/lib/utils/page-title'
import { propertyType } from '@/lib/analytics-wizard/property-types'
import { analyticsPropertyQueryOptions } from '@/lib/react-query/hooks'

/**
 * An app's Releases tab: version adoption and every release with its stage.
 * Shares the Overview's page (header, filters, date range); only the
 * property is loaded ahead, the release reads start with the page. A website
 * or agent has no versions, so its Releases URL opens the Overview.
 */
export const Route = createFileRoute(
  '/_public/projects/$projectId/analytics/$propertyId/releases',
)({
  // Typed by hand: inferred from this route's own loader, `loaderData` comes
  // out as `never` here.
  head: ({
    loaderData,
  }: {
    loaderData?: { property: Models.AnalyticsProperty }
  }) => ({
    meta: [
      {
        title: pageTitle(loaderData?.property?.name ?? 'Property', 'Analytics'),
      },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return undefined

    const { projectId, propertyId } = params
    const property = await context.queryClient
      .ensureQueryData(analyticsPropertyQueryOptions(projectId, propertyId))
      .catch(() => undefined)
    if (property && propertyType(property) !== AnalyticsPropertyType.Mobile) {
      throw redirect({
        to: '/projects/$projectId/analytics/$propertyId',
        params: { projectId, propertyId },
        replace: true,
      })
    }
    return property ? { property } : undefined
  },
  component: PropertyReleasesPage,
})

function PropertyReleasesPage() {
  const { projectId, propertyId } = Route.useParams()
  const { query } = Route.useSearch()
  const loaderData = Route.useLoaderData()
  const navigate = useNavigate()

  // Same `?query=` filters as the Overview, kept on this tab's URL.
  const handleFilterQueryChange = (next: string | undefined) => {
    navigate({
      to: '/projects/$projectId/analytics/$propertyId/releases',
      params: { projectId, propertyId },
      search: next ? { query: next } : {},
      replace: true,
    })
  }

  return (
    <View
      key={`analytics-property-${propertyId}`}
      projectId={projectId}
      propertyId={propertyId}
      tab="releases"
      onBack={() =>
        navigate({
          to: '/projects/$projectId/analytics',
          params: { projectId },
        })
      }
      initialData={loaderData}
      filterQuery={query}
      onFilterQueryChange={handleFilterQueryChange}
    />
  )
}

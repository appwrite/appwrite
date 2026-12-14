import { type DatabaseRouteKind } from '@/lib/database-routes'
import { createFileRoute } from '@tanstack/react-router'
import { Workspace } from '@/components/pages/projects/$projectId/databases/View'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import { parseListSearch } from '@/lib/table-filters/url'
import {
  COLUMNS_INDEXES_DEFAULT_PAGE_SIZE,
  projectQueryOptions,
  tablesQueryOptions,
  databaseQueryOptions,
  tableColumnsQueryOptions,
  tableIndexesQueryOptions,
  tableQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'
import { throwRedirectTablesDbFromCollectionsChild } from '@/lib/database-route-redirects'

const TABLES_PER_PAGE = 100

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/$dbKind/$databaseId/collections/$collectionId/indexes',
)({
  head: ({ loaderData }) => ({
    meta: [
      {
        title: pageTitle(
          (
            loaderData as
              | {
                  database?: { name?: string }
                  collection?: { name?: string }
                }
              | undefined
          )?.collection?.name ??
            (loaderData as { database?: { name?: string } } | undefined)
              ?.database?.name ??
            'Database',
          'Databases',
        ),
      },
    ],
  }),
  validateSearch: listSearchSchema,
  // @ts-expect-error - route tree may infer loader as never; loader returns { database } on client
  loader: async ({ params, context, search: routeSearch }) => {
    // Only run on client side (SDK requires browser environment)
    if (typeof window === 'undefined') {
      return
    }

    const { projectId, dbKind, databaseId, collectionId } = params
    const { queryClient } = context

    if (!projectId || !databaseId || !collectionId) {
      return
    }

    throwRedirectTablesDbFromCollectionsChild(dbKind, 'indexes', {
      projectId,
      dbKind,
      databaseId,
      collectionId,
    })

    const { page, limit, filterQueries: indexesFilterQueries } =
      parseListSearch(routeSearch, {
        page: 1,
        limit: COLUMNS_INDEXES_DEFAULT_PAGE_SIZE,
      })
    const pageIndexed = Math.max(0, page - 1)

    // Fetch project first so setProjectRegion runs and project-scoped calls use the correct regional endpoint
    await queryClient.ensureQueryData(projectQueryOptions(projectId))

    // Fetch critical data before rendering to prevent layout shifts.
    // Prefetch indexes with same filterQueries/page/limit as the View so one request and UI shows filtered list.
    await Promise.all([
      // Fetch tables list - blocks navigation until ready
      queryClient.ensureQueryData(
        tablesQueryOptions(
          projectId,
          databaseId,
          dbKind as DatabaseRouteKind,
          0,
          TABLES_PER_PAGE,
        ),
      ),
      // Fetch database - blocks navigation until ready
      queryClient.ensureQueryData(databaseQueryOptions(projectId, databaseId, dbKind as DatabaseRouteKind)),
      // Fetch columns - blocks navigation until ready
      queryClient.ensureQueryData(
        tableColumnsQueryOptions(
          projectId,
          databaseId,
          dbKind as DatabaseRouteKind,
          collectionId,
        ),
      ),
      // Fetch indexes with URL filters/page/limit so component uses same query key (single request, filtered list)
      queryClient.ensureQueryData(
        tableIndexesQueryOptions(
          projectId,
          databaseId,
          dbKind as DatabaseRouteKind,
          collectionId,
          indexesFilterQueries,
          pageIndexed,
          limit,
        ),
      ),
      // Fetch table - blocks navigation until ready
      queryClient.ensureQueryData(
        tableQueryOptions(
          projectId,
          databaseId,
          dbKind as DatabaseRouteKind,
          collectionId,
        ),
      ),
    ])
    const database = queryClient.getQueryData<{ name?: string }>(
      databaseQueryOptions(projectId, databaseId, dbKind as DatabaseRouteKind).queryKey,
    )
    const collection = queryClient.getQueryData<{ name?: string }>(
      tableQueryOptions(
        projectId,
        databaseId,
        dbKind as DatabaseRouteKind,
        collectionId,
      ).queryKey,
    )
    return { database, collection }
  },
  component: IndexesPage,
})

function IndexesPage() {
  const { databaseId, collectionId } = Route.useParams()

  return (
    <Workspace databaseId={databaseId} tableId={collectionId} activeTab="indexes" />
  )
}

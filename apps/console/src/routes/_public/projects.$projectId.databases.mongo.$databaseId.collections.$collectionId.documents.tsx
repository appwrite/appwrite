import { useCallback } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import {
  mongoDocumentsCountQueryOptions,
  mongoDocumentsQueryOptions,
} from '@/lib/react-query/hooks'
import { mongoDocumentsRequest } from '@/lib/mongo/documents-search'
import {
  mongoDocumentsSearchSchema,
  type MongoDocumentsSearch,
} from '@/lib/mongo/documents-search-schema'
import { MongoDocumentsView } from '@/components/pages/projects/$projectId/databases/mongo/MongoDocumentsView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/documents',
)({
  validateSearch: mongoDocumentsSearchSchema,
  head: ({ params }) => ({
    meta: [
      {
        title: pageTitle(
          normalizeMongoCollectionRouteId(params.collectionId),
          'Databases',
        ),
      },
    ],
  }),
  loaderDeps: ({ search }) => search,
  loader: async ({ params, context, deps }) => {
    if (typeof window === 'undefined') return

    const { projectId, databaseId } = params
    const collection = normalizeMongoCollectionRouteId(params.collectionId)
    const request = mongoDocumentsRequest(deps)
    if (Object.keys(request.errors).length > 0) return

    // Warm the same queries the view reads; a failed query shows on the page.
    await Promise.allSettled([
      request.outOfRange
        ? Promise.resolve()
        : context.queryClient.ensureQueryData(
            mongoDocumentsQueryOptions(
              projectId,
              databaseId,
              collection,
              request.query,
            ),
          ),
      context.queryClient.ensureQueryData(
        mongoDocumentsCountQueryOptions(
          projectId,
          databaseId,
          collection,
          request.countFilter,
          request.countOptions,
        ),
      ),
    ])
  },
  component: MongoDocumentsPage,
})

function MongoDocumentsPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  const search = Route.useSearch()
  const navigate = Route.useNavigate()

  const onSearch = useCallback(
    (next: MongoDocumentsSearch, options?: { replace?: boolean }) => {
      void navigate({ search: next, replace: options?.replace })
    },
    [navigate],
  )

  return (
    <MongoDocumentsView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
      search={search}
      onSearch={onSearch}
    />
  )
}

import { useCallback } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { z } from 'zod'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import { MongoValidationView } from '@/components/pages/projects/$projectId/databases/mongo/MongoValidationView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/validation',
)({
  validateSearch: z.object({
    /** Open with rules generated from a sample of documents (from the Schema tab). */
    generate: z.stringbool().optional().catch(undefined),
  }),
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
  component: MongoValidationPage,
})

function MongoValidationPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  const { generate } = Route.useSearch()
  const navigate = Route.useNavigate()
  const onGenerated = useCallback(
    () => void navigate({ search: {}, replace: true }),
    [navigate],
  )
  return (
    <MongoValidationView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
      generate={generate}
      onGenerated={onGenerated}
    />
  )
}

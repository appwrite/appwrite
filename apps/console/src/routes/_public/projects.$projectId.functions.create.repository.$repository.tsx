/**
 * Function Repository Configuration Route
 *
 * Configure and create a function from a selected Git repository.
 */

import { z } from 'zod'
import { createFileRoute } from '@tanstack/react-router'
import { RepositoryConfigView } from '@/components/pages/projects/$projectId/functions/create/RepositoryConfigView'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/functions/create/repository/$repository',
)({
  validateSearch: z.object({
    installationId: z.string().optional().catch(undefined),
    providerRepositoryId: z.string().optional().catch(undefined),
  }),
  head: () => ({
    meta: [{ title: pageTitle('Create from repository', 'Functions') }],
  }),
  component: RepositoryConfigPage,
})

function RepositoryConfigPage() {
  const { repository } = Route.useParams()
  const search = Route.useSearch()
  return (
    <RepositoryConfigView
      repositoryParam={repository}
      installationIdFromSearch={search.installationId}
      providerRepositoryIdFromSearch={search.providerRepositoryId}
    />
  )
}

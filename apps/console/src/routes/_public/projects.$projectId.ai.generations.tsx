import { createFileRoute, redirect } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/ai/View'
import {
  AI_GENERATIONS_DEFAULT_SORT_BY,
  AI_GENERATIONS_DEFAULT_SORT_ORDER,
  aiGenerationsQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { AI_GENERATIONS_DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import { parseListSearch } from '@/lib/table-filters/url'
import { pageTitle } from '@/lib/utils/page-title'

const searchSchema = listSearchSchema.extend({
  /** Opens the details drawer of this generation. */
  generationId: z.string().optional().catch(undefined),
  /**
   * Opens the create generation drawer on this type once, then is stripped.
   * A provider's page links here with `model` or `provider` to prefill the
   * drawer.
   */
  create: z
    .enum(['text', 'image', 'speech', 'video'])
    .optional()
    .catch(undefined),
  /** Model to prefill, as `<providerId>/<model>`. */
  model: z.string().optional().catch(undefined),
  /** Provider to prefill the model from. */
  provider: z.string().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/generations',
)({
  head: () => ({ meta: [{ title: pageTitle('Generations', 'AI') }] }),
  validateSearch: searchSchema,
  loaderDeps: ({ search }) => ({
    query: search.query,
    page: search.page,
    limit: search.limit,
    sort: search.sort,
  }),
  loader: async ({ params, context, deps }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context
    // A member without this tab's read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      queryClient,
      projectId,
      'generations',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }

    const { page, limit, filterQueries, sort } = parseListSearch(deps, {
      page: 1,
      limit: AI_GENERATIONS_DEFAULT_PAGE_SIZE,
    })

    // Resolves the project region before project-scoped calls. The API refuses
    // generations on a plan without AI: the page shows the upgrade curtain
    // instead of asking for them.
    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    await queryClient
      .ensureQueryData(
        aiGenerationsQueryOptions(
          projectId,
          page - 1,
          limit,
          filterQueries,
          sort?.sortBy ?? AI_GENERATIONS_DEFAULT_SORT_BY,
          sort?.sortOrder ?? AI_GENERATIONS_DEFAULT_SORT_ORDER,
        ),
      )
      .catch(() => null)
  },
  component: AIGenerationsPage,
})

function AIGenerationsPage() {
  const { projectId } = Route.useParams()
  return <View key={`ai-${projectId}-generations`} />
}

import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import {
  escalationsQueryOptions,
  organizationsQueryOptions,
} from '@/lib/react-query/hooks'

export const Route = createFileRoute(
  '/_public/organizations/$orgId/settings/escalations',
)({
  head: () => ({
    meta: [{ title: pageTitle('Escalations', 'Organization') }],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { queryClient } = context
    await Promise.all([
      queryClient.prefetchQuery(organizationsQueryOptions()),
      queryClient
        .ensureQueryData(escalationsQueryOptions(params.orgId))
        .catch(() => undefined),
    ])
  },
  component: EscalationsPage,
})

// The organization overview renders the settings content.
function EscalationsPage() {
  return null
}

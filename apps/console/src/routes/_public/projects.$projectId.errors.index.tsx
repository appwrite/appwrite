import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/errors/View'
import {
  issueListFilter,
  issuesInfiniteQueryOptions,
} from '@/lib/react-query/hooks'
import { listSearchSchema } from '@/lib/table-filters'

export const Route = createFileRoute('/_public/projects/$projectId/errors/')({
  validateSearch: listSearchSchema,
  loaderDeps: ({ search }) => search,
  loader: async ({ params, context, deps }) => {
    if (typeof window === 'undefined') return
    await context.queryClient
      .ensureInfiniteQueryData(
        issuesInfiniteQueryOptions(params.projectId, issueListFilter(deps)),
      )
      .catch(() => undefined)
  },
  component: View,
})

import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/gateway/router/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/gateway/router',
)({
  head: () => ({ meta: [{ title: pageTitle('Router', 'Gateway') }] }),
  component: View,
})

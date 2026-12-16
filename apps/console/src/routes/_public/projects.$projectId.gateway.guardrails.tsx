import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/gateway/guardrails/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/gateway/guardrails',
)({
  head: () => ({ meta: [{ title: pageTitle('Guardrails', 'Gateway') }] }),
  component: View,
})

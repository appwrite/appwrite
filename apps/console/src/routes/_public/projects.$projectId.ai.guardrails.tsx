import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/guardrails/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/guardrails',
)({
  head: () => ({ meta: [{ title: pageTitle('Guardrails', 'AI') }] }),
  component: View,
})

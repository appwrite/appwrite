import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/router/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/projects/$projectId/ai/router')({
  head: () => ({ meta: [{ title: pageTitle('Router', 'AI') }] }),
  component: View,
})

import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/functions/Deployments'
import { listSearchSchema } from '@/lib/table-filters/search-schema'

export const Route = createFileRoute(
  '/_public/projects/$projectId/functions/$functionId/deployments/',
)({
  validateSearch: listSearchSchema,
  component: View,
})

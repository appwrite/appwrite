import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/databases/mongo/settings/Compute'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/settings/compute',
)({
  component: View,
})

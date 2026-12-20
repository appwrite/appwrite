import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/databases/mongo/settings/Storage'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/settings/storage',
)({
  component: View,
})

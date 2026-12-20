import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/providers/$providerId/settings/View'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/$providerId/settings',
)({
  component: ProviderSettingsPage,
})

function ProviderSettingsPage() {
  const { providerId } = Route.useParams()
  return <View key={`ai-provider-settings-${providerId}`} />
}

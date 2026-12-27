import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/providers/$providerId/View'
import { listSearchSchema } from '@/lib/table-filters/search-schema'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/$providerId/',
)({
  validateSearch: listSearchSchema,
  component: ProviderModelsPage,
})

function ProviderModelsPage() {
  const { providerId } = Route.useParams()
  return <View key={`ai-provider-${providerId}`} />
}

import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/videos/$videoId/renditions/View'
import {
  projectQueryOptions,
  videoProfilesQueryOptions,
  videoQueryOptions,
  videoRenditions,
} from '@/lib/react-query/hooks'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/videos/$videoId/renditions',
)({
  validateSearch: listSearchSchema,
  head: () => ({ meta: [{ title: pageTitle('Renditions', 'Videos') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return undefined
    const { projectId, videoId } = params
    const { queryClient } = context

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    const [video] = await Promise.all([
      queryClient.ensureQueryData(videoQueryOptions(projectId, videoId)),
      // The create dialog lists profiles; load them so it opens populated.
      queryClient
        .ensureQueryData(videoProfilesQueryOptions(projectId))
        .catch(() => null),
    ])
    const nested = videoRenditions(video)
    return { renditions: { total: nested.length, renditions: nested } }
  },
  component: RenditionsPage,
})

function RenditionsPage() {
  const initialData = Route.useLoaderData()
  return <View initialData={initialData} />
}

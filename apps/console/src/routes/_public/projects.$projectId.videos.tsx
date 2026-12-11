import { createFileRoute, Outlet } from '@tanstack/react-router'
import { VideoInspectorProvider } from '@/components/pages/projects/$projectId/videos/_components/player/VideoInspectorContext'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/projects/$projectId/videos')({
  head: () => ({ meta: [{ title: pageTitle('Videos') }] }),
  component: VideosLayout,
})

function VideosLayout() {
  return (
    <VideoInspectorProvider>
      <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col">
        <Outlet />
      </div>
    </VideoInspectorProvider>
  )
}

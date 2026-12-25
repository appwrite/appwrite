import { lazy, Suspense } from 'react'
import { createFileRoute, redirect } from '@tanstack/react-router'
import { FullscreenLoader } from '@/components/ui/loader'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { isRewindOver } from '@/lib/rewind/schedule'
import { pageTitle } from '@/lib/utils/page-title'
import { prefetchOptionalAuthHeaderData } from '@/lib/marketing/route-loader'

const RewindView = lazy(() =>
  import('@/components/pages/rewind/View').then((m) => ({ default: m.View })),
)

export const Route = createFileRoute('/_public/rewind')({
  ssr: false,
  component: RewindPage,
  head: () => ({
    meta: [
      { title: pageTitle('Rewind 2026') },
      {
        name: 'description',
        content: 'Take a look back at your year on Appwrite.',
      },
      { name: 'robots', content: 'noindex' },
    ],
  }),
  loader: async ({ context }) => {
    if (typeof window === 'undefined') return
    // The year in review compares against Cloud, so self-hosted has none.
    if (!getActiveProfileFeatures().billing || isRewindOver()) {
      throw redirect({ to: '/', replace: true })
    }
    // Resolve auth before first paint, so guests never see a loading story.
    await prefetchOptionalAuthHeaderData(context.queryClient)
  },
})

function RewindPage() {
  return (
    <Suspense fallback={<FullscreenLoader isVisible />}>
      <RewindView />
    </Suspense>
  )
}

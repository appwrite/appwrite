import { markConsoleShell } from '@/styles/console-shell'
import { useLayoutEffect } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/player/View'
import { setProjectRegionHint } from '@/lib/appwrite/sdk'
import {
  userPlaybackQueryOptions,
  videoQueryOptions,
  videoRenditionsQueryOptions,
} from '@/lib/react-query/hooks/videos'
import { pageTitle } from '@/lib/utils/page-title'
import { parseEmbedPlayerRegion } from '@/lib/videos/embed-player-url'

const playerSearchSchema = z.object({
  project: z.string().optional(),
  // A JWT for the app's signed-in user: the player watches as that user.
  jwt: z.string().optional(),
  // The project's region, written into the link by `getVideoEmbedPlayerQuery`
  // and read by `parseEmbedPlayerRegion`.
  region: z.unknown().optional(),
  // Player options, read leniently by `parseEmbedPlayerOptions` (`start=1m30s`,
  // `autoplay=true`, a bare `?loop`); a value it cannot read is ignored rather
  // than refused.
  start: z.unknown().optional(),
  autoplay: z.unknown().optional(),
  muted: z.unknown().optional(),
  loop: z.unknown().optional(),
  controls: z.unknown().optional(),
  color: z.unknown().optional(),
})

export const Route = createFileRoute('/player/$videoId')({
  ssr: false,
  validateSearch: playerSearchSchema,
  head: () => ({
    meta: [
      { title: pageTitle('Video player') },
      { name: 'robots', content: 'noindex, nofollow' },
      {
        name: 'viewport',
        content: 'width=device-width, initial-scale=1, viewport-fit=cover',
      },
      { name: 'color-scheme', content: 'dark' },
    ],
  }),
  loader: ({ params, context, location }) => {
    markConsoleShell()
    if (typeof window === 'undefined') return
    const search = new URLSearchParams(location.searchStr)
    const projectId = search.get('project')?.trim()
    if (!projectId) return
    // Before the first request. The SDK picks the API host when a call is
    // made, and a manifest's segments are fetched from the host it came from.
    // A hint, not a registered region: anyone can write this link, so it must
    // not replace the region of a project this tab has loaded, nor stand in
    // for loading it.
    const region = parseEmbedPlayerRegion(search.get('region'))
    if (region) setProjectRegionHint(projectId, region)
    const { videoId } = params
    const { queryClient } = context
    // Start the fetch without blocking first paint. The black player frame
    // renders immediately and reads the same query cache.
    const jwt = search.get('jwt')?.trim()
    if (jwt) {
      void queryClient
        .prefetchQuery(userPlaybackQueryOptions(projectId, videoId, jwt))
        .catch(() => {})
      return
    }
    void queryClient
      .prefetchQuery(videoQueryOptions(projectId, videoId))
      .catch(() => {})
    void queryClient
      .prefetchQuery(videoRenditionsQueryOptions(projectId, videoId))
      .catch(() => {})
  },
  component: PlayerPage,
})

function PlayerPage() {
  const { videoId } = Route.useParams()
  useEmbedPlayerDocument()
  return (
    <div className="h-[100dvh] w-full bg-black">
      <View key={`embed-${videoId}`} videoId={videoId} />
    </div>
  )
}

/** Paint the document black before the themed app shell can flash through. */
function useEmbedPlayerDocument() {
  useLayoutEffect(() => {
    const root = document.documentElement
    const { body } = document
    root.classList.add('embed-player')
    root.style.background = '#000'
    body.style.background = '#000'
    return () => {
      root.classList.remove('embed-player')
      root.style.background = ''
      body.style.background = ''
    }
  }, [])
}

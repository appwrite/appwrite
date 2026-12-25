import { createFileRoute } from '@tanstack/react-router'
import { getSharedCardFileUrl, isRewindCardId } from '@/lib/rewind/share'

export const Route = createFileRoute('/_api/rewind/$cardId/og.png')({
  server: {
    handlers: {
      GET: async ({ params }) => {
        if (!isRewindCardId(params.cardId)) {
          return new Response('Not found', { status: 404 })
        }
        try {
          const response = await fetch(getSharedCardFileUrl(params.cardId))
          if (!response.ok) return new Response('Not found', { status: 404 })
          return new Response(await response.arrayBuffer(), {
            headers: {
              'Content-Type': 'image/png',
              'X-Content-Type-Options': 'nosniff',
              // A shared card never changes: a new one gets a new link.
              'Cache-Control': 'public, max-age=31536000, immutable',
            },
          })
        } catch {
          return new Response('Failed to load the card', { status: 502 })
        }
      },
    },
  },
})

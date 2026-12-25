import { useCallback, useEffect, useRef } from 'react'
import {
  createFileRoute,
  Link,
  redirect,
  useNavigate,
} from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { useT } from '@/lib/i18n/translate'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { resolveSiteAssetUrl } from '@/lib/marketing/site-origin'
import { rememberRewindVisit } from '@/lib/rewind/analytics'
import { SHARED_CARD } from '@/lib/rewind/card-canvas'
import { isRewindOver } from '@/lib/rewind/schedule'
import { isRewindCardId } from '@/lib/rewind/share'
import { getPageMetaTags } from '@/lib/seo/page-meta'
import { asRouteHead } from '@/lib/seo/route-head'

/**
 * The link people post. Shows the card with only what its owner left on it,
 * and the way to their own.
 */
export const Route = createFileRoute('/_marketing/rewind/$cardId')({
  ...marketingRouteLifetime,
  staticData: { ...MARKETING_PAGE_ROUTE_STATIC_DATA, showFooter: false },
  ssr: true,
  loader: ({ params }) => {
    if (!getActiveProfileFeatures().billing) {
      throw redirect({ to: '/', replace: true })
    }
    if (!isRewindCardId(params.cardId)) {
      throw redirect({ to: '/rewind', replace: true })
    }
    return { isOver: isRewindOver() }
  },
  head: ({ params }) => {
    const path = `/rewind/${encodeURIComponent(params.cardId)}`
    return asRouteHead([
      ...getPageMetaTags({
        title: "A developer's Appwrite Rewind 2026",
        description: 'Open Rewind 2026 to see your own year on Appwrite.',
        canonical: resolveSiteAssetUrl(path),
        ogImage: resolveSiteAssetUrl(`${path}/og.png`),
        ogImageWidth: SHARED_CARD.width,
        ogImageHeight: SHARED_CARD.height,
      }),
      { name: 'robots', content: 'noindex' },
    ])
  },
  component: SharedCardPage,
})

function SharedCardPage() {
  const t = useT()
  const navigate = useNavigate()
  const { cardId } = Route.useParams()
  const { isOver } = Route.useLoaderData()
  const image = useRef<HTMLImageElement>(null)

  const openRewind = useCallback(
    () => void navigate({ to: '/rewind', replace: true }),
    [navigate],
  )
  useEffect(() => {
    rememberRewindVisit('shared-card')
    // The card can fail to load before the page is ready to notice.
    const node = image.current
    if (node?.complete && node.naturalWidth === 0) openRewind()
  }, [openRewind])

  return (
    <main className="dark flex min-h-[calc(100dvh-56px)] flex-col items-center justify-center gap-6 bg-[#19191c] px-4 py-10 text-[#fafafa] md:gap-8 md:px-10">
      <img
        ref={image}
        src={`/rewind/${encodeURIComponent(cardId)}/og.png`}
        alt={t('Appwrite Rewind 2026')}
        width={SHARED_CARD.width}
        height={SHARED_CARD.height}
        className="h-auto max-h-[calc(100dvh-300px)] w-auto max-w-full rounded-xl md:rounded-2xl"
        onError={openRewind}
      />
      {isOver ? null : (
        <div className="flex flex-col items-center gap-4 text-center md:gap-5">
          <h1 className="font-aeonik-pro text-balance text-[24px] font-medium leading-[1.1] tracking-[-0.02em] md:text-[32px]">
            {t('See your 2026 on Appwrite.')}
          </h1>
          <Button
            asChild
            className="h-11 bg-[#fd366e] px-6 text-white hover:bg-[#fd366e]/90"
          >
            <Link to="/rewind" {...analyticsAttrs('rewind-shared-card-open')}>
              {t('Open Rewind')}
            </Link>
          </Button>
        </div>
      )}
    </main>
  )
}

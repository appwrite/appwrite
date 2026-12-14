import { createFileRoute } from '@tanstack/react-router'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { preloadInitOrgPromoBanner } from '@/lib/marketing/MarketingSiteLayout'
import { getHomePageHead } from '@/components/pages/home/head'
import { View } from '@/components/pages/home/View'

export const Route = createFileRoute('/_marketing/home')({
  ...marketingRouteLifetime,
  staticData: {
    ...MARKETING_PAGE_ROUTE_STATIC_DATA,
    headerBanner: 'init-org-promo',
  },
  ssr: true,
  // The Init banner above the header must be ready before the page paints.
  loader: async () => {
    await preloadInitOrgPromoBanner().catch(() => undefined)
  },
  head: getHomePageHead,
  component: View,
})

import { createFileRoute, notFound } from '@tanstack/react-router'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { getRustHomePageHead } from '@/components/pages/home/head'
import { View } from '@/components/pages/home/View'
import { getProductPageFeatures } from '@/lib/products/availability-ssr'
import { prefetchVisitorCountry } from '@/lib/react-query/hooks/locale'

/** Homepage variant for the completed Rust migration: rust theme, hero benchmark. */
export const Route = createFileRoute('/_marketing/home3')({
  ...marketingRouteLifetime,
  staticData: {
    ...MARKETING_PAGE_ROUTE_STATIC_DATA,
    headerBanner: 'init-org-promo',
  },
  ssr: true,
  // Hidden until launch: 404 while the `rustHome` feature is off.
  beforeLoad: () => {
    if (!getProductPageFeatures().rustHome) throw notFound()
  },
  head: getRustHomePageHead,
  loader: async ({ context }) => {
    await prefetchVisitorCountry(context.queryClient)
  },
  component: RustHomePage,
})

function RustHomePage() {
  return <View variant="rust" />
}

import { createFileRoute } from '@tanstack/react-router'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { View } from '@/components/pages/affiliates/View'
import {
  getMarketingFaqScript,
  getMarketingRouteHead,
} from '@/lib/marketing/route-meta'
import { affiliatesFaqItems } from '@/lib/affiliates/content'

export const Route = createFileRoute('/_marketing/affiliates')({
  ...marketingRouteLifetime,
  staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
  ssr: true,
  head: ({ loaderData }) => {
    const seo = getMarketingRouteHead({
      canonicalPath: '/affiliates',
      pageName: 'Affiliates',
      description:
        'Earn Appwrite Cloud credits by referring developers. Join the Affiliates program, share invite links, and get rewarded when referrals upgrade to Pro.',
    })
    return {
      ...seo,
      scripts: loaderData?.faqItems
        ? [getMarketingFaqScript(loaderData.faqItems)]
        : [],
    }
  },
  loader: async () => ({ faqItems: affiliatesFaqItems }),
  component: AffiliatesPage,
})

function AffiliatesPage() {
  return <View />
}

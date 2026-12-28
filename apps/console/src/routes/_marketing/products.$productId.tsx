import { createFileRoute, notFound } from '@tanstack/react-router'
import { ProductPageLayout } from '@/components/pages/products/ProductPageLayout'
import { isProductReleased } from '@/lib/products/availability'
import { getProductPageFeatures } from '@/lib/products/availability-ssr'
import { loadProductContent } from '@/lib/products/content/load'
import { getProductSchema } from '@/lib/products/seo'
import { isProductId, PRODUCT_REGISTRY } from '@/lib/products/registry'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import {
  getMarketingFaqScript,
  getMarketingRouteHead,
} from '@/lib/marketing/route-meta'
import { stringifyJsonLd } from '@/lib/seo/json-ld'
import { pageTitle } from '@/lib/utils/page-title'
import { translate } from '@/lib/i18n/translate'

export const Route = createFileRoute('/_marketing/products/$productId')({
  ...marketingRouteLifetime,
  staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
  ssr: true,
  beforeLoad: async ({ params }) => {
    if (
      !isProductId(params.productId) ||
      !isProductReleased(params.productId, getProductPageFeatures())
    ) {
      throw notFound()
    }
    const [
      { preloadProductHeroVisuals },
      { preloadProductFeatureSections },
    ] = await Promise.all([
      import('@/lib/products/hero-visuals-lazy'),
      import('@/components/pages/products/ProductFeatureSections'),
    ])
    await Promise.all([
      preloadProductHeroVisuals(params.productId),
      preloadProductFeatureSections(params.productId),
    ])
  },
  loader: async ({ params, context }) => {
    if (!isProductId(params.productId)) throw notFound()
    // Load only the requested product's copy so other products stay split out.
    const content = await loadProductContent(params.productId)
    const { metaTitle, metaDescription, faq } = content
    const [application, breadcrumbs] = getProductSchema({
      id: params.productId,
      name: PRODUCT_REGISTRY[params.productId].name,
      description: metaDescription,
    })
    const head = { metaTitle, metaDescription, faq, application, breadcrumbs }

    if (typeof window !== 'undefined' && params.productId === 'sites') {
      const { queryClient } = context
      const [
        { MARKETING_SITE_TEMPLATES_PROJECT_ID },
        { marketingSiteTemplatesQueryOptions, siteFrameworksQueryOptions },
      ] = await Promise.all([
        import('@/lib/sites/site-template-wizard'),
        import('@/lib/react-query/hooks/sites'),
      ])
      await Promise.all([
        queryClient
          .ensureQueryData(
            siteFrameworksQueryOptions(MARKETING_SITE_TEMPLATES_PROJECT_ID),
          )
          .catch(() => {}),
        queryClient.ensureQueryData(marketingSiteTemplatesQueryOptions()).catch(
          () => {},
        ),
      ])
    }

    return { head, content }
  },
  head: ({ params, loaderData }) => {
    const content = loaderData?.head
    if (!isProductId(params.productId) || !content) {
      return { meta: [{ title: pageTitle('Product') }] }
    }

    const product = PRODUCT_REGISTRY[params.productId]
    const pageName = content.metaTitle
      ? translate(content.metaTitle)
      : product.name
    const metaDescription = translate(content.metaDescription)
    const ogImageSubtitle =
      content.metaDescription.trim() !== product.name.trim()
        ? metaDescription
        : translate(product.tagline)

    return {
      ...getMarketingRouteHead({
        canonicalPath: `/products/${params.productId}`,
        pageName,
        description: metaDescription,
        ogImageEyebrow: 'Products',
        ogImageTitle: pageName,
        ogImageSubtitle,
      }),
      scripts: [
        {
          type: 'application/ld+json',
          children: stringifyJsonLd({
            ...content.application,
            description: metaDescription,
          }),
        },
        {
          type: 'application/ld+json',
          children: stringifyJsonLd(content.breadcrumbs),
        },
        ...(content.faq.length ? [getMarketingFaqScript(content.faq)] : []),
      ],
    }
  },
  component: ProductPage,
})

function ProductPage() {
  const { productId } = Route.useParams()
  const { content } = Route.useLoaderData()

  if (!isProductId(productId) || !content) {
    throw notFound()
  }

  return <ProductPageLayout content={content} />
}

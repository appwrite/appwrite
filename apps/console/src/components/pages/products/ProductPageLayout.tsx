import '@/styles/products.css'
import { useMemo } from 'react'
import { Link } from '@tanstack/react-router'
import { MarketingFaqSection } from '@/components/pages/marketing/MarketingFaqSection'
import { ProductExploreSection } from '@/components/pages/products/ProductExploreSection'
import { ProductFeatureSections } from '@/components/pages/products/ProductFeatureSections'
import { ProductToolsSection } from '@/components/pages/products/ProductToolsSection'
import { ProductCtaSection } from '@/components/pages/products/_components/ProductCtaSection'
import { ProductHero } from '@/components/pages/products/_components/ProductHero'
import { ProductHeroLogoStrip } from '@/components/pages/products/_components/ProductHeroLogoStrip'
import { ProductHeroIcon } from '@/components/pages/products/_components/ProductHeroIcon'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { PRODUCT_HERO_LOGO_STRIPS } from '@/lib/products/hero-logo-strip'
import {
  getLazyProductHeroArt,
  getLazyProductHeroScatter,
} from '@/lib/products/hero-visuals-lazy'
import { PRODUCT_REGISTRY } from '@/lib/products/registry'
import { getProductTheme, productToneAttrs } from '@/lib/products/theme'
import type { ProductPageContent } from '@/lib/products/types'
import { useI18n } from '@/lib/i18n'

type ProductPageLayoutProps = {
  content: ProductPageContent
}

type PageLayoutCopy = ReturnType<typeof useI18n>['catalog']['website']['products']['pageLayout']

/** App Store first, Google Play second, for a product that ships as a mobile app. */
function ProductStoreButtons({
  apps,
  copy,
}: {
  apps: NonNullable<ProductPageContent['apps']>
  copy: PageLayoutCopy
}) {
  return (
    <>
      <Button variant="brandCta" size="lg" className="h-10 text-[14px]" asChild>
        <a
          href={apps.appStore}
          target="_blank"
          rel="noopener noreferrer"
          {...analyticsAttrs('product-app-store')}
        >
          {copy.appStore}
        </a>
      </Button>
      <Button variant="outline" size="lg" className="h-10 bg-background/60 text-[14px]" asChild>
        <a
          href={apps.googlePlay}
          target="_blank"
          rel="noopener noreferrer"
          {...analyticsAttrs('product-google-play')}
        >
          {copy.googlePlay}
        </a>
      </Button>
    </>
  )
}

export function ProductPageLayout({ content }: ProductPageLayoutProps) {
  const { catalog } = useI18n()
  const pageLayoutCopy = catalog.website.products.pageLayout
  const productNamesCopy = catalog.website.products.productNames
  const product = PRODUCT_REGISTRY[content.id]
  const theme = getProductTheme(content.id)
  const ProductIcon = product.icon
  const heroLogoStrip = PRODUCT_HERO_LOGO_STRIPS[content.id]
  const heroArt = useMemo(
    () => getLazyProductHeroArt(content.id),
    [content.id],
  )
  const heroScatter = useMemo(
    () => getLazyProductHeroScatter(content.id),
    [content.id],
  )
  const productName = productNamesCopy[content.id] ?? product.name

  return (
    <div className="relative min-w-0 bg-background" {...productToneAttrs(theme)}>
      <ProductHero
        layout={theme.heroLayout}
        badge={<ProductHeroIcon icon={ProductIcon} name={productName} />}
        title={content.hero.title}
        description={content.hero.description}
        art={heroArt}
        scatter={heroScatter}
        stats={content.hero.stats}
        footer={
          heroLogoStrip ? (
            <ProductHeroLogoStrip config={heroLogoStrip} className={heroScatter ? 'lg:hidden' : undefined} />
          ) : undefined
        }
      >
        {content.apps ? (
          <ProductStoreButtons apps={content.apps} copy={pageLayoutCopy} />
        ) : (
          <Button variant="brandCta" size="lg" className="h-10 text-[14px]" asChild>
            <Link
              to="/sign-up"
              search={{ redirect: '/' }}
              {...analyticsAttrs('product-start-building')}
            >
              {pageLayoutCopy.startBuilding}
            </Link>
          </Button>
        )}
        {content.apps ? null : product.docsPath ? (
          <Button variant="outline" size="lg" className="h-10 bg-background/60 text-[14px]" asChild>
            <a href={product.docsPath} {...analyticsAttrs('product-view-docs')}>
              {pageLayoutCopy.viewDocs}
            </a>
          </Button>
        ) : (
          <Button variant="outline" size="lg" className="h-10 bg-background/60 text-[14px]" asChild>
            <Link to="/pricing" {...analyticsAttrs('product-view-pricing')}>
              {pageLayoutCopy.viewPricing}
            </Link>
          </Button>
        )}
      </ProductHero>

      <ProductFeatureSections productId={content.id} />

      <ProductToolsSection productId={content.id} />

      <MarketingFaqSection items={content.faq} />

      <ProductCtaSection
        icon={ProductIcon}
        title={content.cta.title}
        description={content.cta.description}
      >
        {content.apps ? (
          <ProductStoreButtons apps={content.apps} copy={pageLayoutCopy} />
        ) : (
          <>
            <Button variant="brandCta" size="lg" className="h-10 text-[14px]" asChild>
              <Link
                to="/sign-up"
                search={{ redirect: '/' }}
                {...analyticsAttrs('product-start-building')}
              >
                {pageLayoutCopy.startBuilding}
              </Link>
            </Button>
            <Button variant="outline" size="lg" className="h-10 bg-background/60 text-[14px]" asChild>
              <Link to="/pricing" {...analyticsAttrs('product-view-pricing')}>
                {pageLayoutCopy.viewPricing}
              </Link>
            </Button>
          </>
        )}
      </ProductCtaSection>

      <ProductExploreSection currentProductId={content.id} />
    </div>
  )
}

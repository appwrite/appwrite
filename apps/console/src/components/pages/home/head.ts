import { getEnglishCatalog } from '@/lib/i18n'
import {
  getMarketingHomeOgImage,
  getMarketingPageMetaTags,
  MARKETING_HOMEPAGE_TITLE,
} from '@/lib/marketing/route-meta'
import { getDefaultSiteOrigin } from '@/lib/marketing/site-origin'
import { NOINDEX_FOLLOW_ROBOTS_META } from '@/lib/seo/indexing'
import { stringifyJsonLd } from '@/lib/seo/json-ld'
import { getOrganizationSchema, getWebSiteSchema } from '@/lib/seo/organization'

// Route heads load with the route tree on every page, so they live apart from
// the homepage they describe.

/** Bump when replacing homepage hero dashboard screenshots so caches refetch. */
const HOME_HERO_IMAGE_CACHE_BUST = '20260729'
export const HOME_HERO_LIGHT_SRC = `/images/heroes/console-app-light.avif?v=${HOME_HERO_IMAGE_CACHE_BUST}`
export const HOME_HERO_LIGHT_SM_SRC = `/images/heroes/console-app-light-sm.avif?v=${HOME_HERO_IMAGE_CACHE_BUST}`
export const HOME_HERO_DARK_SRC = `/images/heroes/console-app-dark.avif?v=${HOME_HERO_IMAGE_CACHE_BUST}`
export const HOME_HERO_DARK_SM_SRC = `/images/heroes/console-app-dark-sm.avif?v=${HOME_HERO_IMAGE_CACHE_BUST}`
export const HOME_HERO_LIGHT_SRCSET = `${HOME_HERO_LIGHT_SM_SRC} 800w, ${HOME_HERO_LIGHT_SRC} 1920w`
export const HOME_HERO_DARK_SRCSET = `${HOME_HERO_DARK_SM_SRC} 800w, ${HOME_HERO_DARK_SRC} 1920w`
export const HOME_HERO_SIZES =
  '(max-width: 640px) calc(100vw - 24px), (max-width: 1024px) calc(100vw - 48px), 1344px'

/** `/` and `/home` render the same page; both point search engines at `/`. */
export function getHomePageHead() {
  const canonical = `${getDefaultSiteOrigin()}/`
  return {
    meta: [
      ...getMarketingPageMetaTags({
        pageName: 'Home',
        title: MARKETING_HOMEPAGE_TITLE,
        description: getEnglishCatalog().website.home.seoDescription,
        ogImage: getMarketingHomeOgImage(),
      }),
      { property: 'og:url', content: canonical },
    ],
    links: [
      { rel: 'canonical', href: canonical },
      // The site defaults to dark theme regardless of OS prefers-color-scheme;
      // preloading only the responsive dark asset avoids downloading both 1920px heroes.
      {
        rel: 'preload' as const,
        as: 'image' as const,
        href: HOME_HERO_DARK_SRC,
        imageSrcSet: HOME_HERO_DARK_SRCSET,
        imageSizes: HOME_HERO_SIZES,
        fetchPriority: 'high' as const,
      },
    ],
    scripts: [
      {
        type: 'application/ld+json',
        children: stringifyJsonLd({
          '@context': 'https://schema.org',
          '@graph': [getOrganizationSchema(), getWebSiteSchema()],
        }),
      },
    ],
  }
}

/**
 * `/home1`: the factory hero. Same canonical as `/`, kept out of search, and
 * no hero screenshot preload because the Console sits lower on the page.
 */
export function getFactoryHomePageHead() {
  const head = getHomePageHead()
  return {
    ...head,
    meta: [...head.meta, NOINDEX_FOLLOW_ROBOTS_META],
    links: head.links.filter((link) => link.rel !== 'preload'),
  }
}

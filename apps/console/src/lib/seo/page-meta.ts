import { getSeoSiteOrigin } from '@/lib/marketing/site-origin'
import {
  buildOgImageUrl,
  OG_IMAGE_HEIGHT,
  OG_IMAGE_WIDTH,
  type OgImageParams,
} from '@/lib/seo/og-image'

export const SEO_SITE_NAME = 'Appwrite'

export type PageSeoOptions = {
  title: string
  description?: string
  canonical?: string
  ogType?: string
  ogImage?: string
  ogImageWidth?: number
  ogImageHeight?: number
  ogImageParams?: OgImageParams
  siteName?: string
  siteOrigin?: string
}

function stripPageTitleSuffix(title: string): string {
  return title.replace(/\s·\sAppwrite$/u, '').trim() || title
}

function inferOgImageMimeType(ogImage: string): string | undefined {
  const path = ogImage.split('?')[0]?.toLowerCase() ?? ''
  if (path.endsWith('.png') || path.endsWith('/og/image.png') || path.endsWith('/og/init.png')) {
    return 'image/png'
  }
  if (path.endsWith('.jpg') || path.endsWith('.jpeg')) {
    return 'image/jpeg'
  }
  if (path.endsWith('.webp')) {
    return 'image/webp'
  }
  if (path.endsWith('.avif')) {
    return 'image/avif'
  }
  return undefined
}

type PageMetaTag =
  | { title: string }
  | { name: string; content: string }
  | { property: string; content: string }

export function getPageMetaTags(
  options: PageSeoOptions,
): readonly PageMetaTag[] {
  const siteOrigin = getSeoSiteOrigin(options.siteOrigin)
  const ogImage =
    options.ogImage ??
    buildOgImageUrl(
      options.ogImageParams ?? { title: stripPageTitleSuffix(options.title) },
      siteOrigin,
    )
  const ogImageType = inferOgImageMimeType(ogImage)

  return [
    { title: options.title },
    ...(options.description
      ? [{ name: 'description', content: options.description }]
      : []),
    { property: 'og:title', content: options.title },
    ...(options.description
      ? [{ property: 'og:description', content: options.description }]
      : []),
    { property: 'og:site_name', content: options.siteName ?? SEO_SITE_NAME },
    { property: 'og:type', content: options.ogType ?? 'website' },
    ...(options.canonical ? [{ property: 'og:url', content: options.canonical }] : []),
    { property: 'og:image', content: ogImage },
    ...(ogImage.startsWith('https://')
      ? [{ property: 'og:image:secure_url', content: ogImage }]
      : []),
    ...(ogImageType ? [{ property: 'og:image:type', content: ogImageType }] : []),
    { property: 'og:image:width', content: String(options.ogImageWidth ?? OG_IMAGE_WIDTH) },
    { property: 'og:image:height', content: String(options.ogImageHeight ?? OG_IMAGE_HEIGHT) },
    { name: 'twitter:card', content: 'summary_large_image' },
    { name: 'twitter:title', content: options.title },
    ...(options.description
      ? [{ name: 'twitter:description', content: options.description }]
      : []),
    { name: 'twitter:image', content: ogImage },
  ]
}

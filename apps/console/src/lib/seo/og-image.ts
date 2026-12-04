import { parseCoverRenderData } from '@/lib/cover-generator/parse-params'
import { DEFAULT_COVER_THEME_ID, type CoverThemeId } from '@/lib/cover-generator/themes'
import type { CoverRenderData } from '@/lib/cover-generator/types'
import { getSeoSiteOrigin } from '@/lib/marketing/site-origin'

export const OG_IMAGE_PATH = '/og/image.png'
export const OG_COVER_PATH = '/og/cover.jpg'

/** Classic Open Graph canvas (≈1.91:1). Distinct from the 16:9 blog cover artboard. */
export const OG_IMAGE_WIDTH = 1200
export const OG_IMAGE_HEIGHT = 630

export type OgImageParams = {
  title: string
  subtitle?: string
  eyebrow?: string
  cta?: string
  theme?: CoverThemeId
}

const OG_TITLE_MAX_LENGTH = 120
const OG_SUBTITLE_MAX_LENGTH = 200
const OG_EYEBROW_MAX_LENGTH = 40
const OG_CTA_MAX_LENGTH = 32

function truncateOgText(value: string, maxLength: number): string {
  const trimmed = value.trim()
  if (trimmed.length <= maxLength) return trimmed
  const cut = trimmed.slice(0, maxLength - 1)
  const lastSpace = cut.lastIndexOf(' ')
  const kept = lastSpace > maxLength / 2 ? cut.slice(0, lastSpace) : cut
  return `${kept.trimEnd()}…`
}

export function buildOgImageUrl(
  params: OgImageParams,
  siteOrigin?: string,
): string {
  const searchParams = new URLSearchParams()
  searchParams.set('title', truncateOgText(params.title, OG_TITLE_MAX_LENGTH))

  if (params.subtitle?.trim()) {
    searchParams.set(
      'subtitle',
      truncateOgText(params.subtitle, OG_SUBTITLE_MAX_LENGTH),
    )
  }

  if (params.eyebrow?.trim()) {
    searchParams.set(
      'eyebrow',
      truncateOgText(params.eyebrow, OG_EYEBROW_MAX_LENGTH),
    )
  }

  if (params.cta?.trim()) {
    searchParams.set('cta', truncateOgText(params.cta, OG_CTA_MAX_LENGTH))
  }

  if (params.theme) {
    searchParams.set('theme', params.theme)
  }

  return `${getSeoSiteOrigin(siteOrigin)}${OG_IMAGE_PATH}?${searchParams.toString()}`
}

/** X and LinkedIn cannot render AVIF cards, so AVIF covers are served as JPEG. */
export function buildOgCoverUrl(cover: string, siteOrigin?: string): string {
  if (!cover.startsWith('/')) return cover

  const origin = getSeoSiteOrigin(siteOrigin)
  if (!cover.endsWith('.avif')) return `${origin}${cover}`

  return `${origin}${OG_COVER_PATH}?${new URLSearchParams({ path: cover }).toString()}`
}

export function parseOgImageRenderData(
  searchParams: URLSearchParams,
): CoverRenderData {
  const params = new URLSearchParams(searchParams)
  params.set('template', 'simple-title')
  params.set('format', 'png')
  params.set('width', String(OG_IMAGE_WIDTH))
  params.set('height', String(OG_IMAGE_HEIGHT))

  if (!params.get('theme')?.trim()) {
    params.set('theme', DEFAULT_COVER_THEME_ID)
  }

  return parseCoverRenderData(params)
}

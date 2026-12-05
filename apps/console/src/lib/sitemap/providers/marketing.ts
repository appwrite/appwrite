import { SECRET_CAMPAIGN_PATHS } from '@/lib/campaigns/secret/registry'
import {
  MARKETING_PAGE_PATHS,
  UNLAUNCHED_MARKETING_PATHS,
} from '@/lib/marketing/marketing-page-paths'
import { getLastChanged } from '../content-dates'
import type { SitemapChangeFreq, SitemapEntry } from '../types'

const NON_HTML_MARKETING_PATHS = new Set(['/llms/txt', '/llms-full/txt'])

/** Paid campaign landing pages, homepage variants and unlaunched pages are noindex, so they stay out of the sitemap. */
const NOINDEX_MARKETING_PATHS = new Set<string>([
  ...SECRET_CAMPAIGN_PATHS,
  '/home1',
  '/home3',
  ...UNLAUNCHED_MARKETING_PATHS,
])

const LEGAL_PATHS = new Set(['/privacy', '/terms', '/cookies', '/baa'])

/** `/home` renders the homepage too, but its canonical URL is `/`. */
function toSitemapPath(path: string): string {
  return path === '/home' ? '/' : path
}

/** Solution pages share one view; their copy lives in the solutions library. */
const SOLUTION_PATHS = new Set(['/startups', '/agencies', '/innovation-teams'])

/** Index pages that list other content: their own entries carry the dates. */
const LISTING_PATHS = new Set(['/blog', '/changelog', '/integrations'])

/** The files a marketing page's content comes from, for `<lastmod>`. */
function marketingSources(path: string): string[] {
  if (path === '/') return ['src/components/pages/home']
  if (path === '/pricing') return ['src/components/pages/pricing', 'src/lib/pricing']
  if (LEGAL_PATHS.has(path) || LISTING_PATHS.has(path)) return []
  if (SOLUTION_PATHS.has(path)) {
    return ['src/components/pages/solutions', 'src/lib/solutions/content.ts']
  }

  const [section, id] = path.slice(1).split('/')
  if (section === 'products') return [`src/lib/products/content/${id}.ts`]
  if (section === 'alternative-to') return [`src/lib/alternatives/content/${id}.ts`]
  return [`src/components/pages/${section}`]
}

function marketingPriority(path: string): number {
  if (path === '/') return 1
  if (path === '/pricing' || path.startsWith('/products/')) return 0.9
  if (path === '/docs' || path === '/blog' || path === '/changelog' || path === '/threads') return 0.8
  if (path.startsWith('/alternative-to/')) return 0.8
  if (LEGAL_PATHS.has(path)) return 0.3
  return 0.7
}

function marketingChangeFreq(path: string): SitemapChangeFreq {
  if (LEGAL_PATHS.has(path)) return 'yearly'
  if (path === '/assets') return 'monthly'
  return 'weekly'
}

export function getMarketingSitemapEntries(): SitemapEntry[] {
  return MARKETING_PAGE_PATHS.filter(
    (path) => !NON_HTML_MARKETING_PATHS.has(path) && !NOINDEX_MARKETING_PATHS.has(path),
  )
    .map(toSitemapPath)
    .map((path) => ({
      path,
      lastmod: getLastChanged(marketingSources(path)),
      priority: marketingPriority(path),
      changefreq: marketingChangeFreq(path),
    }))
    .sort((a, b) => a.path.localeCompare(b.path))
}

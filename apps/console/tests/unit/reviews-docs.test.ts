import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { setExperimentEnabled } from '@/lib/experiments'
import { isFeatureGatedDocsSlugHidden } from '@/lib/docs/feature-gated-docs'
import { DOCS_PAGES } from '@/lib/docs/generated/manifest'
import { getDocsGlobalNav } from '@/lib/docs/navigation'
import { getAllDocsSectionNavs } from '@/lib/docs/navigation/section-navs'
import { searchDocs } from '@/lib/docs/search'
import type { DocsNavTree } from '@/lib/docs/types'
import { buildDocsLlmsTxt } from '@/lib/seo/llms'
import { getDocsSitemapEntries } from '@/lib/sitemap/providers/docs'

const globals = globalThis as { window?: unknown; localStorage?: unknown }
const originalWindow = globals.window
const originalLocalStorage = globals.localStorage

function hrefs(navigation: DocsNavTree): string[] {
  return navigation.flatMap((entry) =>
    'items' in entry ? entry.items.map((item) => item.href) : [entry.href],
  )
}

function isReviewsPath(path: string): boolean {
  return (
    path === '/docs/products/reviews' ||
    path.startsWith('/docs/products/reviews/')
  )
}

/**
 * The Reviews docs left the Previews menu at launch. The product itself still
 * follows the `reviews` flag, so the docs must not.
 */
describe('reviews docs', () => {
  beforeEach(() => {
    const storage = new Map<string, string>()
    const localStorage = {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => void storage.set(key, value),
      removeItem: (key: string) => void storage.delete(key),
    }
    globals.localStorage = localStorage
    globals.window = {
      localStorage,
      location: new URL('https://cloud.appwrite.io/docs'),
      dispatchEvent: () => true,
    }
    setExperimentEnabled('reviews', false)
  })

  afterEach(() => {
    globals.window = originalWindow
    globals.localStorage = originalLocalStorage
  })

  test('are open while the reviews flag is off', () => {
    expect(isFeatureGatedDocsSlugHidden('products/reviews')).toBe(false)
    expect(isFeatureGatedDocsSlugHidden('products/reviews/billing')).toBe(false)
    expect(hrefs(getDocsGlobalNav('developers'))).toContain(
      '/docs/products/reviews',
    )
    expect(
      getAllDocsSectionNavs().some(
        (config) => config.prefix === 'products/reviews',
      ),
    ).toBe(true)
    expect(searchDocs('reviews').map((page) => page.slug)).toContain(
      'products/reviews',
    )
  })

  test('are listed in the anonymous sitemap and llms.txt', () => {
    globals.window = undefined
    expect(
      getDocsSitemapEntries().some((entry) => isReviewsPath(entry.path)),
    ).toBe(true)
    expect(buildDocsLlmsTxt(DOCS_PAGES)).toContain('/docs/products/reviews')
  })
})

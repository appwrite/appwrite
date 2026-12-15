/**
 * Build-time prerender scope for `FOR_SITES=true` builds.
 *
 * - `none`: skip marketing/blog/changelog/docs prerendering (only `/init` is
 *   emitted). Used for self-hosted images that never serve marketing routes.
 * - `core` (default): keeps peak RSS under ~4GB on smaller workers by emitting
 *   core marketing, blog index/categories/authors, and integration pages while
 *   leaving blog posts, changelog entries, and docs on SSR.
 * - `full`: also emits static HTML for every public blog post, changelog entry,
 *   and Markdoc docs page (used in staging and Cloud production Docker builds).
 *   Threads (~14k detail pages) and API reference matrices stay SSR-only.
 */
export type SitesPrerenderScope = 'none' | 'core' | 'full'

export function getSitesPrerenderScope(): SitesPrerenderScope {
  const raw = process.env.SITES_PRERENDER_SCOPE?.trim().toLowerCase()
  if (raw === 'none') return 'none'
  if (raw === 'full') return 'full'
  return 'core'
}

export function sitesPrerenderIncludesMarketing(): boolean {
  return getSitesPrerenderScope() !== 'none'
}

export function sitesPrerenderIncludesBlogPosts(): boolean {
  return getSitesPrerenderScope() === 'full'
}

export function sitesPrerenderIncludesChangelogEntries(): boolean {
  return getSitesPrerenderScope() === 'full'
}

export function sitesPrerenderIncludesDocs(): boolean {
  return getSitesPrerenderScope() === 'full'
}

/** Thread index, detail, and author pages are never prerendered. */
export function sitesPrerenderIncludesThreads(): boolean {
  return false
}

export function getSitesPrerenderConcurrency(): number {
  const parsed = Number(process.env.SITES_PRERENDER_CONCURRENCY ?? 1)
  return Number.isFinite(parsed) ? Math.max(1, parsed) : 1
}

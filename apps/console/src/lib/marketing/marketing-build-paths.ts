/**
 * Marketing and docs routes built as static HTML at build time (`FOR_SITES=true`).
 * Console, auth, threads, and API reference matrices stay SSR/SPA at runtime.
 *
 * Node-only: do not import this module from client components.
 */
import { getBlogPrerenderPaths, getBlogPrerenderPathsFromClient, isBlogPrerenderPath } from '../blog/prerender-paths'
import {
  getChangelogEntryPrerenderPaths,
  getChangelogEntryPrerenderPathsFromClient,
} from '../changelog/prerender-paths'
import {
  getDocsPrerenderPaths,
  getDocsPrerenderPathsFromClient,
  isDocsPrerenderPath,
} from '../docs/prerender-paths'
import {
  getIntegrationPrerenderPaths,
  isIntegrationPrerenderPath,
} from '../integrations/prerender-paths'
import { isThreadsRoutePath } from '../threads/prerender-paths'
import {
  MARKETING_PAGE_PATHS,
  UNLAUNCHED_MARKETING_PATHS,
} from './marketing-page-paths'
import {
  getSitesPrerenderScope,
  sitesPrerenderIncludesBlogPosts,
  sitesPrerenderIncludesChangelogEntries,
  sitesPrerenderIncludesDocs,
  sitesPrerenderIncludesMarketing,
  sitesPrerenderIncludesThreads,
} from './sites-prerender-scope'

export const MARKETING_PRERENDER_PATHS = MARKETING_PAGE_PATHS.filter(
  (path) => !UNLAUNCHED_MARKETING_PATHS.includes(path),
)

export function getAllMarketingPrerenderPaths(
  clientDirectory?: string,
): readonly string[] {
  if (!clientDirectory && !sitesPrerenderIncludesMarketing()) {
    return []
  }

  const changelogPaths = clientDirectory
    ? getChangelogEntryPrerenderPathsFromClient(clientDirectory)
    : sitesPrerenderIncludesChangelogEntries()
      ? getChangelogEntryPrerenderPaths()
      : []
  const blogPaths = clientDirectory
    ? getBlogPrerenderPathsFromClient(clientDirectory)
    : getBlogPrerenderPaths({
        includePosts: sitesPrerenderIncludesBlogPosts(),
      })
  const docsPaths = clientDirectory
    ? getDocsPrerenderPathsFromClient(clientDirectory)
    : sitesPrerenderIncludesDocs()
      ? getDocsPrerenderPaths()
      : []
  const integrationPaths = getIntegrationPrerenderPaths()

  return [
    ...new Set([
      ...MARKETING_PRERENDER_PATHS,
      ...changelogPaths,
      ...blogPaths,
      ...docsPaths,
      ...integrationPaths,
    ]),
  ]
}

export function isMarketingPrerenderPath(
  path: string,
  options?: { includeScopedEntries?: boolean },
): boolean {
  const normalized = path.replace(/\/+$/, '') || '/'
  const includeScoped = options?.includeScopedEntries ?? false

  if (isThreadsRoutePath(normalized)) {
    return sitesPrerenderIncludesThreads()
  }

  if (!includeScoped && !sitesPrerenderIncludesMarketing()) {
    return false
  }

  if ((MARKETING_PRERENDER_PATHS as readonly string[]).includes(normalized)) {
    return true
  }

  if (normalized.startsWith('/changelog/entry/')) {
    return includeScoped || sitesPrerenderIncludesChangelogEntries()
  }

  if (normalized.startsWith('/blog/post/')) {
    return includeScoped || sitesPrerenderIncludesBlogPosts()
  }

  if (normalized === '/docs' || normalized.startsWith('/docs/')) {
    return (
      (includeScoped || sitesPrerenderIncludesDocs()) &&
      isDocsPrerenderPath(normalized)
    )
  }

  if (isBlogPrerenderPath(normalized)) return true

  return isIntegrationPrerenderPath(normalized)
}

export function getSitesPrerenderBuildSummary(): string {
  const scope = getSitesPrerenderScope()
  const paths = getAllMarketingPrerenderPaths()
  return `SITES prerender scope=${scope} pages=${String(paths.length)}`
}

/** Built marketing HTML pages (excludes llms txt exports). */
export function isMarketingHtmlPrerenderPath(
  path: string,
  options?: { includeScopedEntries?: boolean },
): boolean {
  const normalized = path.replace(/\/+$/, '') || '/'
  return isMarketingPrerenderPath(normalized, options) && !normalized.endsWith('/txt')
}

/**
 * File under dist/client for a built marketing URL (e.g. /home -> home/index.html).
 * Ignores runtime SITES_PRERENDER_SCOPE so blog posts and changelog entries
 * prerendered at build time are served even when the runtime env omits that var.
 */
export function getMarketingPrerenderHtmlFile(urlPath: string): string | null {
  if (!isMarketingHtmlPrerenderPath(urlPath, { includeScopedEntries: true })) {
    return null
  }
  const segment = urlPath.replace(/^\/+|\/+$/g, '')
  if (!segment) return null
  return `${segment}/index.html`
}

/** Candidate HTML files under dist/client (subfolder index first, flat fallback). */
export function getMarketingPrerenderHtmlFileCandidates(
  urlPath: string,
): readonly string[] {
  const primary = getMarketingPrerenderHtmlFile(urlPath)
  if (!primary) return []
  const segment = urlPath.replace(/^\/+|\/+$/g, '')
  return [primary, `${segment}.html`]
}

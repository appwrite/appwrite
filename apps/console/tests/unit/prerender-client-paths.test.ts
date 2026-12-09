import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { afterEach, describe, expect, test } from 'bun:test'
import { getBlogPrerenderPathsFromClient } from '@/lib/blog/prerender-paths'
import { getChangelogEntryPrerenderPathsFromClient } from '@/lib/changelog/prerender-paths'
import { isFeatureGatedDocsSlugHidden } from '@/lib/docs/feature-gated-docs'
import {
  getDocsPrerenderPaths,
  getDocsPrerenderPathsFromClient,
  isDocsPrerenderPath,
} from '@/lib/docs/prerender-paths'
import { getDocsRedirectTarget } from '@/lib/docs/redirects'
import {
  getInitPrerenderHtmlFile,
  getInitPrerenderHtmlFileCandidates,
} from '@/lib/init/init-prerender-paths'
import {
  getAllMarketingPrerenderPaths,
  getMarketingPrerenderHtmlFile,
  getMarketingPrerenderHtmlFileCandidates,
  isMarketingPrerenderPath,
} from '@/lib/marketing/marketing-build-paths'

function withPrerenderScope<T>(scope: string | undefined, fn: () => T): T {
  const previous = process.env.SITES_PRERENDER_SCOPE
  if (scope === undefined) {
    delete process.env.SITES_PRERENDER_SCOPE
  } else {
    process.env.SITES_PRERENDER_SCOPE = scope
  }
  try {
    return fn()
  } finally {
    if (previous === undefined) {
      delete process.env.SITES_PRERENDER_SCOPE
    } else {
      process.env.SITES_PRERENDER_SCOPE = previous
    }
  }
}

describe('prerendered client HTML path resolution', () => {
  let root = ''

  afterEach(() => {
    if (root) {
      rmSync(root, { recursive: true, force: true })
      root = ''
    }
  })

  function writeHtml(relativePath: string) {
    const file = join(root, relativePath)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, '<!DOCTYPE html><html><body>ok</body></html>')
  }

  test('resolves TanStack Start subfolder index.html files by default', () => {
    expect(getMarketingPrerenderHtmlFile('/home')).toBe('home/index.html')
    expect(getMarketingPrerenderHtmlFile('/products/databases')).toBe(
      'products/databases/index.html',
    )
    expect(getMarketingPrerenderHtmlFile('/blog/2')).toBe('blog/2/index.html')
    expect(getMarketingPrerenderHtmlFile('/docs')).toBe('docs/index.html')
    expect(getMarketingPrerenderHtmlFile('/docs/products/auth')).toBe(
      'docs/products/auth/index.html',
    )
    expect(getMarketingPrerenderHtmlFile('/docs/llms.txt')).toBeNull()
    expect(getMarketingPrerenderHtmlFile('/docs/products/auth.md')).toBeNull()
    expect(
      getMarketingPrerenderHtmlFile('/docs/references/cloud/client-web/account'),
    ).toBeNull()
    expect(getMarketingPrerenderHtmlFile('/llms/txt')).toBeNull()
    expect(getMarketingPrerenderHtmlFile('/threads/abc')).toBeNull()

    expect(getMarketingPrerenderHtmlFileCandidates('/pricing')).toEqual([
      'pricing/index.html',
      'pricing.html',
    ])

    expect(getInitPrerenderHtmlFile('/init')).toBe('init/index.html')
    expect(getInitPrerenderHtmlFileCandidates('/init')).toEqual([
      'init/index.html',
      'init.html',
    ])
  })

  test('maps prerendered blog posts, changelog entries, and docs even when SITES_PRERENDER_SCOPE is unset at runtime', () => {
    withPrerenderScope(undefined, () => {
      expect(getMarketingPrerenderHtmlFile('/blog/post/my-post')).toBe(
        'blog/post/my-post/index.html',
      )
      expect(getMarketingPrerenderHtmlFile('/changelog/entry/2026-01-01')).toBe(
        'changelog/entry/2026-01-01/index.html',
      )
      expect(getMarketingPrerenderHtmlFile('/docs')).toBe('docs/index.html')
      expect(getMarketingPrerenderHtmlFile('/docs/products/auth')).toBe(
        'docs/products/auth/index.html',
      )
    })
  })

  test('respects none, core, and full prerender scopes at build time', () => {
    withPrerenderScope('none', () => {
      expect(getAllMarketingPrerenderPaths()).toEqual([])
      expect(isMarketingPrerenderPath('/home')).toBe(false)
      expect(isMarketingPrerenderPath('/docs/products/auth')).toBe(false)
    })

    withPrerenderScope('core', () => {
      const paths = new Set(getAllMarketingPrerenderPaths())
      expect(paths.has('/home')).toBe(true)
      expect(paths.has('/blog')).toBe(true)
      expect(paths.has('/docs')).toBe(false)
      expect(isMarketingPrerenderPath('/blog/post/example')).toBe(false)
      expect(isMarketingPrerenderPath('/changelog/entry/2026-01-01')).toBe(false)
      expect(isMarketingPrerenderPath('/docs/products/auth')).toBe(false)
    })

    withPrerenderScope('full', () => {
      const paths = new Set(getAllMarketingPrerenderPaths())
      expect(paths.has('/home')).toBe(true)
      expect(paths.has('/docs')).toBe(true)
      expect(paths.has('/docs/quick-starts')).toBe(true)
      expect(paths.has('/docs/products/auth')).toBe(true)
      expect(isMarketingPrerenderPath('/blog/post/example')).toBe(true)
      expect(isMarketingPrerenderPath('/changelog/entry/2026-01-01')).toBe(true)
      expect(isMarketingPrerenderPath('/docs/products/auth')).toBe(true)
      expect(isMarketingPrerenderPath('/docs/products/agent')).toBe(false)
      expect(
        isMarketingPrerenderPath('/docs/references/cloud/client-web/account'),
      ).toBe(false)
    })
  })

  test('docs prerender list never includes redirected or hidden docs slugs', () => {
    const docsPaths = getDocsPrerenderPaths()
    expect(docsPaths.length).toBeGreaterThan(700)
    expect(docsPaths).toContain('/docs')
    expect(docsPaths).toContain('/docs/quick-starts')
    expect(docsPaths).toContain('/docs/tutorials')
    expect(docsPaths).toContain('/docs/products/auth')

    for (const urlPath of docsPaths) {
      expect(isDocsPrerenderPath(urlPath)).toBe(true)
      if (
        urlPath === '/docs' ||
        urlPath === '/docs/quick-starts' ||
        urlPath === '/docs/tutorials'
      ) {
        continue
      }
      const slug = urlPath.slice('/docs/'.length)
      expect(getDocsRedirectTarget(slug)).toBeNull()
      expect(
        isFeatureGatedDocsSlugHidden(slug, {
          deferPartnersOnServer: true,
          deferAnalyticsOnServer: true,
          deferVideosOnServer: true,
          deferMonitorsOnServer: true,
          deferBeepOnServer: true,
          deferZeroOnServer: true,
        }),
      ).toBe(false)
    }
  })

  test('discovers subfolder index.html and legacy flat .html blog, changelog, and docs files from dist/client', () => {
    root = mkdtempSync(join(tmpdir(), 'prerender-client-paths-'))

    writeHtml('home/index.html')
    writeHtml('blog/index.html')
    writeHtml('blog/2/index.html')
    writeHtml('blog/10/index.html')
    writeHtml('blog/3.html')
    writeHtml('blog/post/post-a/index.html')
    writeHtml('blog/post/post-b.html')
    writeHtml('blog/categories/products/index.html')
    writeHtml('blog/author/eldad-fux/index.html')
    writeHtml('changelog/entry/2026-01-01/index.html')
    writeHtml('changelog/entry/2025-12-01.html')
    writeHtml('docs/index.html')
    writeHtml('docs/quick-starts/index.html')
    writeHtml('docs/products/auth/index.html')
    writeHtml('docs/advanced/billing/abuse/index.html')

    expect(getBlogPrerenderPathsFromClient(root)).toEqual([
      '/blog',
      '/blog/2',
      '/blog/3',
      '/blog/10',
      '/blog/post/post-a',
      '/blog/post/post-b',
      '/blog/categories/products',
      '/blog/author/eldad-fux',
    ])

    expect(getChangelogEntryPrerenderPathsFromClient(root)).toEqual([
      '/changelog/entry/2025-12-01',
      '/changelog/entry/2026-01-01',
    ])

    expect(getDocsPrerenderPathsFromClient(root)).toEqual([
      '/docs',
      '/docs/advanced/billing/abuse',
      '/docs/products/auth',
      '/docs/quick-starts',
    ])

    const allPaths = getAllMarketingPrerenderPaths(root)
    expect(allPaths).toContain('/home')
    expect(allPaths).toContain('/blog/2')
    expect(allPaths).toContain('/blog/post/post-a')
    expect(allPaths).toContain('/blog/categories/products')
    expect(allPaths).toContain('/blog/author/eldad-fux')
    expect(allPaths).toContain('/changelog/entry/2026-01-01')
    expect(allPaths).toContain('/docs')
    expect(allPaths).toContain('/docs/products/auth')
    expect(allPaths).toContain('/docs/advanced/billing/abuse')
  })
})

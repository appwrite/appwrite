import { useLocation } from '@tanstack/react-router'
import type { DocsPageData } from '@/lib/docs/types'
import { getDocsPage } from '@/lib/docs/content'
import { DOCS_CONTENT_HMR_EVENT } from '@/lib/docs/docs-content-hmr-runtime'
import {
  pageHasDocsPrompt,
  resolveDocsPagePrompt,
} from '@/lib/docs/route-prompts'
import { docsArticlePathForSlug } from '@/lib/docs/docs-scroll'
import { normalizeDocsRoutePathname } from '@/lib/docs/docs-slug'
import {
  getPageSurfaceOffsetTop,
  getPageSurfaceScrollState,
  scrollPageSurfaceTo,
} from '@/lib/layout/marketing-document-scroll'
import { startTransition, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { DocsLayout } from './DocsLayout'
import { DocsMarkdown } from './DocsMarkdown'
import { DocsPageHeaderActions } from './DocsPageHeaderActions'
import { DocsPromptBanner } from './DocsPromptBanner'
import { DocsPromptProvider } from './DocsPromptContext'

type ViewProps = {
  page: DocsPageData
}

function readDocsScrollTop(): number {
  return getPageSurfaceScrollState().scrollTop
}

function writeDocsScrollTop(scrollTop: number) {
  scrollPageSurfaceTo(scrollTop, 'auto')
}

function isSameDocsPage(a: DocsPageData, b: DocsPageData): boolean {
  return (
    a.meta.slug === b.meta.slug &&
    a.content === b.content &&
    a.rawContent === b.rawContent &&
    a.meta.title === b.meta.title &&
    a.meta.description === b.meta.description
  )
}

export function View({ page: initialPage }: ViewProps) {
  const [page, setPage] = useState(initialPage)
  const { pathname, hash } = useLocation()
  const pageRef = useRef(page)
  const hasHandledInitialHashRef = useRef(false)
  pageRef.current = page

  useLayoutEffect(() => {
    if (isSameDocsPage(pageRef.current, initialPage)) return
    if (pageRef.current.meta.slug === initialPage.meta.slug) return

    // Swap destination article content before paint so hash scrolling does not
    // run against stale markup or snap after the user already scrolled.
    setPage(initialPage)
  }, [initialPage])

  useEffect(() => {
    if (isSameDocsPage(pageRef.current, initialPage)) return
    if (pageRef.current.meta.slug !== initialPage.meta.slug) return

    startTransition(() => {
      setPage(initialPage)
    })
  }, [initialPage])

  useLayoutEffect(() => {
    const isInitialMount = !hasHandledInitialHashRef.current
    hasHandledInitialHashRef.current = true

    // Use loader data for the destination slug so hash scrolling does not wait
    // on deferred local page state (which lets users scroll before a late snap).
    if (
      normalizeDocsRoutePathname(pathname) !==
        docsArticlePathForSlug(initialPage.meta.slug) ||
      !hash
    ) {
      return
    }

    // On initial SSR hydration, the browser has already scrolled natively to
    // the fragment (or the user has already scrolled away). Do not fight an
    // existing non-zero scroll position on initial hydration.
    if (isInitialMount && getPageSurfaceScrollState().scrollTop > 0) {
      return
    }

    let id = hash.replace(/^#/, '')
    try {
      id = decodeURIComponent(id)
    } catch {
      // A malformed escape can still be a literal heading ID.
    }
    const target = document.getElementById(id)
    if (!target) return
    const main = document.getElementById('main-content')
    if (main && !main.contains(target)) return

    const margin = parseFloat(getComputedStyle(target).scrollMarginTop) || 0
    scrollPageSurfaceTo(getPageSurfaceOffsetTop(target) - margin, 'instant')
  }, [pathname, hash, initialPage.meta.slug])

  useEffect(() => {
    if (!import.meta.env.DEV) return

    let cancelled = false

    const refresh = () => {
      const scrollTop = readDocsScrollTop()
      void getDocsPage(initialPage.meta.slug).then((next) => {
        if (cancelled || !next) return
        if (isSameDocsPage(pageRef.current, next)) return
        startTransition(() => {
          setPage(next)
        })
        // Restore scroll after layout so content swap does not jump to the bottom.
        requestAnimationFrame(() => {
          writeDocsScrollTop(scrollTop)
          requestAnimationFrame(() => writeDocsScrollTop(scrollTop))
        })
      })
    }

    window.addEventListener(DOCS_CONTENT_HMR_EVENT, refresh)
    return () => {
      cancelled = true
      window.removeEventListener(DOCS_CONTENT_HMR_EVENT, refresh)
    }
  }, [initialPage.meta.slug])

  const promptText = resolveDocsPagePrompt(page.meta.slug, page.promptPath)
  const hasPrompt = pageHasDocsPrompt(page.meta.slug, page.promptPath)
  const isPromptOnlyPage =
    page.meta.slug.startsWith('tooling/ai/quickstart-prompts/') &&
    page.meta.slug !== 'tooling/ai/quickstart-prompts'
  const headerActions = (
    <DocsPageHeaderActions slug={page.meta.slug} showCopyPage={!hasPrompt} />
  )

  return (
    <DocsPromptProvider promptText={promptText}>
      <DocsLayout
        slug={page.meta.slug}
        title={page.meta.title}
        description={page.meta.description}
        readingTimeMinutes={page.meta.readingTimeMinutes}
        toc={page.toc}
        headerActions={headerActions}
        showStepNav={page.meta.layout === 'tutorial'}
      >
        {promptText ? (
          <DocsPromptBanner
            prompt={promptText}
            showPromptPreview={!isPromptOnlyPage}
          />
        ) : null}
        <DocsMarkdown content={page.content} />
      </DocsLayout>
    </DocsPromptProvider>
  )
}

import { createFileRoute, notFound, redirect } from '@tanstack/react-router'
import { NotFoundView } from '@/components/error/NotFound'
import { View } from '@/components/pages/docs/View'
import { getProfileFeaturesForCookieHeader } from '@/lib/console-profiles'
import { getDocsMarkdownExport, getDocsPage } from '@/lib/docs/content'
import { isFeatureGatedDocsSlugHidden } from '@/lib/docs/feature-gated-docs'
import { isMonitorsDocsSlug } from '@/lib/docs/monitors-docs-feature'
import { getDocsRedirectTarget } from '@/lib/docs/redirects'
import { getProductPageFeatures } from '@/lib/products/availability-ssr'
import { respondWithPrebuiltOrRuntime } from '@/lib/seo/export-response'
import { generateDocsLlmsTxt } from '@/lib/seo/llms-content'
import { trackServerPageview } from '@/lib/server-analytics'
import { getDocsRouteHead } from '@/lib/docs/route-meta'
import {
  getDocsArticleSchema,
  getDocsBreadcrumbSchema,
  getDocsFaqSchema,
} from '@/lib/docs/seo'
import { stringifyJsonLd } from '@/lib/seo/json-ld'

const DOCS_LLMS_TXT_SPLAT = 'llms.txt'

export const Route = createFileRoute('/docs/$')({
  ssr: true,
  notFoundComponent: NotFoundView,
  server: {
    handlers: {
      GET: async ({ params, request, next }) => {
        const splat = params._splat ?? ''

        if (splat === DOCS_LLMS_TXT_SPLAT) {
          trackServerPageview(request)
          return respondWithPrebuiltOrRuntime(
            'docs/llms.txt',
            'text/markdown; charset=utf-8',
            () => generateDocsLlmsTxt(),
          )
        }

        if (!splat.endsWith('.md')) {
          return next()
        }

        const slug = splat.slice(0, -3)
        // Match the HTML route: partners, analytics, and videos docs stay available on
        // the server until the client can apply a local override. A hard 404
        // here made `/docs/partners/...md` fail while the page itself rendered.
        // Zero and Beep docs follow the server flag: a Markdown export has no
        // client to apply an override, so it would publish them before launch.
        if (
          isFeatureGatedDocsSlugHidden(slug, {
            deferPartnersOnServer: true,
            deferAnalyticsOnServer: true,
            deferVideosOnServer: true,
            deferMonitorsOnServer: true,
          })
        ) {
          return new Response('Not found', { status: 404 })
        }
        // Monitors docs follow the `alerts` preview, which reaches the server
        // through the debug profile cookie.
        if (
          isMonitorsDocsSlug(slug) &&
          !getProfileFeaturesForCookieHeader(request.headers.get('cookie'))
            .alerts
        ) {
          return new Response('Not found', { status: 404 })
        }

        const markdown = await getDocsMarkdownExport(slug)
        if (!markdown) {
          return new Response('Not found', { status: 404 })
        }

        trackServerPageview(request)

        return new Response(markdown, {
          headers: {
            'Content-Type': 'text/markdown; charset=utf-8',
            // A shared cache would hand a preview reader's copy of Monitors
            // docs to readers without the preview.
            'Cache-Control': isMonitorsDocsSlug(slug)
              ? 'private, no-store'
              : 'public, max-age=3600',
          },
        })
      },
    },
  },
  beforeLoad: ({ params }) => {
    const splat = params._splat ?? ''
    if (splat === DOCS_LLMS_TXT_SPLAT || splat.endsWith('.md')) return
    // A redirected slug is never rendered, and the loader gates its target,
    // so an old gated URL such as a moved Partners page still forwards.
    if (getDocsRedirectTarget(splat)) return

    if (
      isFeatureGatedDocsSlugHidden(splat, {
        deferPartnersOnServer: true,
        deferAnalyticsOnServer: true,
        deferVideosOnServer: true,
        deferMonitorsOnServer: true,
        deferBeepOnServer: true,
        deferZeroOnServer: true,
      })
    ) {
      throw redirect({ to: '/docs', replace: true })
    }
    // The server reads the `alerts` preview from the debug profile cookie, so
    // it doesn't render Monitors docs for anyone without the preview.
    if (isMonitorsDocsSlug(splat) && !getProductPageFeatures().alerts) {
      throw redirect({ to: '/docs', replace: true })
    }
  },
  loader: async ({ params }) => {
    const splat = params._splat ?? ''
    if (splat === DOCS_LLMS_TXT_SPLAT || splat.endsWith('.md')) {
      throw notFound()
    }

    const redirectTarget = getDocsRedirectTarget(splat)
    if (redirectTarget) {
      const targetSlug = redirectTarget.pathname
        .replace(/^\/docs\/?/, '')
        .replace(/\/+$/, '')
      if (
        isFeatureGatedDocsSlugHidden(targetSlug, {
          deferPartnersOnServer: true,
          deferAnalyticsOnServer: true,
          deferVideosOnServer: true,
          deferMonitorsOnServer: true,
          deferBeepOnServer: true,
          deferZeroOnServer: true,
        })
      ) {
        throw redirect({ to: '/docs', replace: true })
      }
      throw redirect({
        to: redirectTarget.pathname,
        hash: redirectTarget.hash,
        replace: true,
      })
    }

    const page = await getDocsPage(splat)
    if (!page) {
      throw notFound()
    }

    return { page }
  },
  head: ({ loaderData }) => {
    if (!loaderData?.page) return {}
    const { meta, slug } = { meta: loaderData.page.meta, slug: loaderData.page.meta.slug }
    const seo = getDocsRouteHead({ ...meta, slug })
    return {
      ...seo,
      links: [
        ...seo.links,
        ...(slug
          ? [
              {
                rel: 'alternate',
                type: 'text/markdown',
                href: `/docs/${slug}.md`,
              },
            ]
          : []),
      ],
      scripts: [
        {
          type: 'application/ld+json',
          children: stringifyJsonLd(getDocsBreadcrumbSchema(meta, slug)),
        },
        {
          type: 'application/ld+json',
          children: stringifyJsonLd(getDocsArticleSchema(meta, slug)),
        },
        ...(meta.faqs?.length
          ? [
              {
                type: 'application/ld+json' as const,
                children: stringifyJsonLd(getDocsFaqSchema(meta.faqs)),
              },
            ]
          : []),
      ],
    }
  },
  component: DocsArticlePage,
})

function DocsArticlePage() {
  const { page } = Route.useLoaderData()
  return <View page={page} />
}

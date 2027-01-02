import { createFileRoute, notFound, redirect } from '@tanstack/react-router'
import { NotFoundView } from '@/components/error/NotFound'
import { View } from '@/components/pages/docs/View'
import { getDocsMarkdownExport, getDocsPage } from '@/lib/docs/content'
import { isFeatureGatedDocsSlugHidden } from '@/lib/docs/feature-gated-docs'
import { getDocsRedirectTarget } from '@/lib/docs/redirects'
import { respondWithPrebuiltOrRuntime } from '@/lib/seo/export-response'
import { generateDocsLlmsTxt } from '@/lib/seo/llms-content'
import { trackServerPageview } from '@/lib/server-analytics'
import { getDocsRouteHead } from '@/lib/docs/route-meta'
import { PREFERS_MARKDOWN_HEADER } from '@/lib/seo/markdown-negotiation'
import { MARKETING_SITE_ORIGIN } from '@/lib/marketing/urls'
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

        // A page URL that prefers Markdown gets the same export as its `.md` URL.
        const isMarkdownUrl = splat.endsWith('.md')
        if (
          !isMarkdownUrl &&
          request.headers.get(PREFERS_MARKDOWN_HEADER) !== '1'
        ) {
          return next()
        }

        const slug = isMarkdownUrl
          ? splat.slice(0, -3)
          : splat.replace(/\/+$/, '')

        // Match the HTML route: partners and analytics docs stay available on
        // the server until the client can apply a local override. A hard 404
        // here made `/docs/partners/...md` fail while the page itself rendered.
        // Zero and Beep docs follow the server flag: a Markdown export has no
        // client to apply an override, so it would publish them before launch.
        const isHidden = isFeatureGatedDocsSlugHidden(slug, {
          deferPartnersOnServer: true,
          deferAnalyticsOnServer: true,
        })
        const markdown = isHidden ? null : await getDocsMarkdownExport(slug)

        if (!markdown) {
          // A page URL falls back to HTML, which also keeps redirects working.
          return isMarkdownUrl
            ? new Response('Not found', { status: 404 })
            : next()
        }

        trackServerPageview(request)

        const headers = new Headers({
          'Content-Type': 'text/markdown; charset=utf-8',
          'Cache-Control': isMarkdownUrl ? 'public, max-age=3600' : 'no-store',
        })
        if (!isMarkdownUrl) {
          // Not cached: a CDN that ignores `Vary` could serve this to browsers.
          headers.set('Vary', 'Accept')
          headers.set(
            'Link',
            `<${MARKETING_SITE_ORIGIN}/docs/${slug}>; rel="canonical"`,
          )
        }

        return new Response(markdown, { headers })
      },
    },
  },
  beforeLoad: ({ params }) => {
    const splat = params._splat ?? ''
    if (splat === DOCS_LLMS_TXT_SPLAT || splat.endsWith('.md')) return

    if (
      isFeatureGatedDocsSlugHidden(splat, {
        deferPartnersOnServer: true,
        deferAnalyticsOnServer: true,
        deferBeepOnServer: true,
        deferZeroOnServer: true,
      })
    ) {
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

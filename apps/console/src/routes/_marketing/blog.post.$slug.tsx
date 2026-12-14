import { createFileRoute, notFound } from '@tanstack/react-router'
import { PostView } from '@/components/pages/blog/PostView'
import {
  getBlogMarkdownExport,
  getBlogPost,
  getBlogPostMeta,
  getPostCategoryLabel,
  getPrimaryPostCategorySlug,
  resolveBlogAuthors,
} from '@/lib/blog/content'
import {
  getBlogBreadcrumbSchema,
  getBlogFaqSchema,
  getBlogPostDiscordEmbed,
  getBlogPostSchema,
} from '@/lib/blog/seo'
import { getBlogPostRouteHead } from '@/lib/blog/route-meta'
import { getRequestSiteOrigin } from '@/lib/marketing/site-origin'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { getDiscordEmbedScript } from '@/lib/seo/discord-embed'
import { stringifyJsonLd } from '@/lib/seo/json-ld'
import { NOINDEX_ROBOTS_META, NOINDEX_ROBOTS_HEADER } from '@/lib/seo/indexing'
import { BLOG_RSS_PATH } from '@/lib/seo/rss'
import { trackServerPageview } from '@/lib/server-analytics'

export const Route = createFileRoute('/_marketing/blog/post/$slug')({
  ...marketingRouteLifetime,
  staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
  ssr: true,
  server: {
    handlers: {
      GET: async ({ params, request, next }) => {
        const slug = params.slug
        if (!slug.endsWith('.md')) {
          return next()
        }

        const postSlug = slug.slice(0, -3)
        const markdown = await getBlogMarkdownExport(postSlug)
        if (!markdown) {
          return new Response('Not found', { status: 404 })
        }

        trackServerPageview(request)

        const postMeta = getBlogPostMeta(postSlug)
        return new Response(markdown, {
          headers: {
            'Content-Type': 'text/markdown; charset=utf-8',
            'Cache-Control': 'public, max-age=3600',
            // Drafts are only reachable with the blogDrafts flag on; keep them
            // out of search indexes even then.
            ...(postMeta?.draft
              ? { 'X-Robots-Tag': NOINDEX_ROBOTS_HEADER }
              : {}),
          },
        })
      },
    },
  },
  loader: async ({ params }) => {

    if (params.slug.endsWith('.md')) {
      throw notFound()
    }

    const post = await getBlogPost(params.slug)
    if (!post) {
      throw notFound()
    }

    const authors = resolveBlogAuthors(post.author)
    const categoryLabel = getPostCategoryLabel(post)
    const primaryCategorySlug = getPrimaryPostCategorySlug(post)
    const { renderBlogPostBodies } = await import(
      '@/lib/blog/render-blog-markdoc-html'
    )

    return {
      post,
      authors,
      categoryLabel,
      primaryCategorySlug,
      ...(await renderBlogPostBodies(post)),
    }
  },
  head: ({ loaderData }) => {
    if (!loaderData?.post) return {}

    const siteOrigin = getRequestSiteOrigin()
    const seoOptions = { siteOrigin }
    const { authors, categoryLabel, primaryCategorySlug } = loaderData
    const scripts = [
      {
        type: 'application/ld+json',
        children: stringifyJsonLd(getBlogPostSchema(loaderData.post, authors, seoOptions)),
      },
      {
        type: 'application/ld+json',
        children: stringifyJsonLd(
          getBlogBreadcrumbSchema([
            { name: 'Blog', path: '/blog' },
            {
              name: categoryLabel,
              path: `/blog/categories/${primaryCategorySlug}`,
            },
            { name: loaderData.post.title, path: loaderData.post.href },
          ]),
        ),
      },
    ]

    if (loaderData.post.faqs?.length) {
      scripts.push({
        type: 'application/ld+json',
        children: stringifyJsonLd(getBlogFaqSchema(loaderData.post.faqs)),
      })
    }

    const discordEmbed = getDiscordEmbedScript(
      getBlogPostDiscordEmbed(loaderData.post, authors, seoOptions),
    )
    const seo = getBlogPostRouteHead(loaderData.post, authors, seoOptions)

    return {
      meta: [
        ...seo.meta,
        // Draft pages only render with the blogDrafts flag on; never index them.
        ...(loaderData.post.draft ? [NOINDEX_ROBOTS_META] : []),
      ],
      links: [
        ...seo.links,
        ...(loaderData.post.cover
          ? [
              {
                rel: 'preload' as const,
                as: 'image' as const,
                href: loaderData.post.cover,
                fetchPriority: 'high' as const,
              },
            ]
          : []),
        {
          rel: 'alternate',
          type: 'application/rss+xml',
          title: 'Appwrite Blog',
          href: BLOG_RSS_PATH,
        },
        {
          rel: 'alternate',
          type: 'text/markdown',
          href: `${loaderData.post.href}.md`,
        },
      ],
      scripts: discordEmbed ? [...scripts, discordEmbed] : scripts,
    }
  },
  component: BlogPostPage,
})

function BlogPostPage() {
  const { post, contentHtml, faqs } = Route.useLoaderData()

  return <PostView post={post} contentHtml={contentHtml} faqs={faqs} />
}

/**
 * Generates static docs exports for SEO and LLM crawlers:
 * curated llms.txt hub, docs/llms.txt, section indexes, discovery JSON, llms-full.txt.
 * Sitemaps are generated via generate:sitemap.
 * Run manually when docs change: bun run generate:docs-exports
 */
import { createHash } from 'node:crypto'
import { mkdir, readFile, readdir, writeFile } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isRemovedBlogPost, parseBlogFrontmatter } from '../src/lib/blog/frontmatter'
import { parseChangelogFrontmatter } from '../src/lib/changelog/frontmatter'
import { DOCS_PAGES } from '../src/lib/docs/generated/manifest'
import { isFeatureGatedDocsSlugHidden } from '../src/lib/docs/feature-gated-docs'
import {
  buildAgentSkillsDiscoveryDocument,
  buildAiCatalogDocument,
  buildArdDocument,
  buildMcpDocsServerCard,
  buildMcpServerCard,
  serializeDiscoveryJson,
} from '../src/lib/seo/agent-discovery'
import { getListedAlternativeIds } from '../src/lib/alternatives/availability'
import {
  buildAlternativeMarkdownExport,
  getAllAlternativeLlmsMeta,
} from '../src/lib/alternatives/markdown-export'
import {
  buildAppwriteLlmsTxt,
  buildAlternativesMarkdownIndex,
  buildBlogMarkdownIndex,
  buildChangelogMarkdownIndex,
  buildDocsLlmsTxt,
  buildDocsMarkdownIndex,
  buildIntegrationsMarkdownIndex,
} from '../src/lib/seo/llms'
import type { LlmsContentMeta } from '../src/lib/seo/llms'
import { buildForAgentsMarkdown } from '../src/lib/for-agents/content'
import { buildPricingMarkdown } from '../src/lib/pricing/markdown'
import { buildAuthMarkdown } from '../src/lib/seo/auth-markdown'
import { MARKDOWN_TWIN_PAGES } from '../src/lib/seo/markdown-twins'
import { pageHtmlToMarkdown } from '../src/lib/seo/page-markdown'
import { getProductionRobotsTxt } from '../src/lib/seo/robots'
import { markdocToMarkdown } from '../src/lib/seo/markdoc-to-markdown'
import { generateAgentSetupMarkdown } from '../src/lib/seo/agent-setup'

const __dirname = dirname(fileURLToPath(import.meta.url))
const VIBES_ROOT = join(__dirname, '..')
const PUBLIC_DIR = join(VIBES_ROOT, 'public')
const DOCS_DIR = join(VIBES_ROOT, 'src', 'content', 'docs')
const BLOG_POSTS_DIR = join(VIBES_ROOT, 'src', 'content', 'blog', 'posts')
const CHANGELOG_DIR = join(VIBES_ROOT, 'src', 'content', 'changelog', 'entries')
const INTEGRATIONS_DIR = join(VIBES_ROOT, 'src', 'content', 'integrations')
const DOCS_PARTIALS_DIR = join(VIBES_ROOT, 'src', 'content', 'docs-partials')

const SITE_ORIGIN = process.env.VITE_SITE_ORIGIN ?? 'https://appwrite.io'

function stripFrontmatter(text: string): string {
  return text.replace(/^---[\s\S]*?---\s*/m, '')
}

function demoteHeadings(text: string, levels = 2): string {
  return text.replace(/^(#{1,6})\s/gm, (_, hashes: string) => {
    const next = Math.min(hashes.length + levels, 6)
    return '#'.repeat(next) + ' '
  })
}

function stripFirstH1(text: string): string {
  return text.replace(/^#\s+.+\n+/, '')
}

function parseBoolean(value: unknown): boolean {
  return value === true || value === 'true'
}

function asString(value: unknown): string | undefined {
  return typeof value === 'string' && value.trim() ? value : undefined
}

async function readMarkdocFiles(
  directory: string,
): Promise<{ slug: string; raw: string }[]> {
  if (!existsSync(directory)) return []

  const filenames = (await readdir(directory)).filter((filename) =>
    filename.endsWith('.markdoc'),
  )

  return Promise.all(
    filenames.map(async (filename) => ({
      slug: filename.replace(/\.markdoc$/, ''),
      raw: await readFile(join(directory, filename), 'utf-8'),
    })),
  )
}

/** Public blog posts (drafts, unlisted, and removed excluded), newest first. */
async function collectBlogMeta(): Promise<(LlmsContentMeta & { date: string })[]> {
  const postsBySlug = new Map<string, LlmsContentMeta & { date: string }>()

  for (const { slug, raw } of await readMarkdocFiles(BLOG_POSTS_DIR)) {
    const { frontmatter } = parseBlogFrontmatter(raw)
    if (
      parseBoolean(frontmatter.draft) ||
      parseBoolean(frontmatter.unlisted) ||
      isRemovedBlogPost(frontmatter)
    ) {
      postsBySlug.delete(slug)
      continue
    }

    postsBySlug.set(slug, {
      slug,
      title: asString(frontmatter.title) ?? slug,
      description: asString(frontmatter.description),
      date:
        frontmatter.date instanceof Date
          ? frontmatter.date.toISOString()
          : (asString(frontmatter.date) ?? ''),
    })
  }

  return [...postsBySlug.values()].sort(
    (a, b) => new Date(b.date).getTime() - new Date(a.date).getTime(),
  )
}

/** Changelog entries, newest first (slugs are dates). */
async function collectChangelogMeta(): Promise<LlmsContentMeta[]> {
  const entries = (await readMarkdocFiles(CHANGELOG_DIR)).map(({ slug, raw }) => {
    const { frontmatter } = parseChangelogFrontmatter(raw)
    return {
      slug,
      title: asString(frontmatter.title) ?? slug,
      description: asString(frontmatter.description),
      date: asString(frontmatter.date) ?? slug,
    }
  })

  return entries.sort(
    (a, b) => new Date(b.date).getTime() - new Date(a.date).getTime(),
  )
}

/** Integrations sorted by title (matches runtime ordering). */
async function collectIntegrationsMeta(): Promise<LlmsContentMeta[]> {
  const integrations = (await readMarkdocFiles(INTEGRATIONS_DIR)).map(
    ({ slug, raw }) => {
      const { frontmatter } = parseBlogFrontmatter(raw)
      return {
        slug,
        title: asString(frontmatter.title) ?? slug,
        description: asString(frontmatter.description),
      }
    },
  )

  return integrations.sort((a, b) => a.title.localeCompare(b.title))
}

async function collectContentMeta() {
  const [blog, changelog, integrations] = await Promise.all([
    collectBlogMeta(),
    collectChangelogMeta(),
    collectIntegrationsMeta(),
  ])
  return { blog, changelog, integrations }
}

async function walkMarkdocFiles(dir: string): Promise<string[]> {
  const files: string[] = []
  const entries = await readdir(dir, { withFileTypes: true })

  for (const entry of entries) {
    const fullPath = join(dir, entry.name)
    if (entry.isDirectory()) {
      files.push(...(await walkMarkdocFiles(fullPath)))
    } else if (entry.name === 'index.markdoc') {
      files.push(fullPath)
    }
  }

  return files
}

function slugFromPath(filePath: string): string {
  const rel = relative(DOCS_DIR, dirname(filePath))
  return rel === '' ? '' : rel.replace(/\\/g, '/')
}

async function loadPartials(): Promise<Map<string, string>> {
  const partials = new Map<string, string>()
  if (!existsSync(DOCS_PARTIALS_DIR)) return partials

  for (const filename of await readdir(DOCS_PARTIALS_DIR)) {
    if (!filename.endsWith('.md')) continue
    partials.set(
      filename,
      await readFile(join(DOCS_PARTIALS_DIR, filename), 'utf-8'),
    )
  }

  return partials
}

function resolvePartials(content: string, partials: Map<string, string>): string {
  return content.replace(
    /\{%\s*partial\s+file="([^"]+)"\s*\/%\}/g,
    (_, fileName: string) => partials.get(fileName) ?? '',
  )
}

async function generateLlmsFullTxt(): Promise<string> {
  const files = await walkMarkdocFiles(DOCS_DIR)
  const partials = await loadPartials()
  const contentBySlug = new Map<string, string>()

  for (const filePath of files) {
    contentBySlug.set(slugFromPath(filePath), await readFile(filePath, 'utf-8'))
  }

  const sections = DOCS_PAGES.map((page) => {
    if (isFeatureGatedDocsSlugHidden(page.slug, { deferPartnersOnServer: true })) {
      return null
    }
    const raw = contentBySlug.get(page.slug)
    if (!raw) return null

    const href = page.slug ? `${SITE_ORIGIN}/docs/${page.slug}` : `${SITE_ORIGIN}/docs`
    let body = markdocToMarkdown(
      stripFrontmatter(resolvePartials(raw, partials)),
    )
    body = stripFirstH1(body)
    body = demoteHeadings(body)

    return `## ${page.title}\n\nURL: ${href}\n\n${body.trim()}`
  }).filter(Boolean)

  return sections.join('\n\n---\n\n') + '\n'
}

type ExportFile = { relativePath: string; contents: string }

async function fetchOk(url: string, accept?: string): Promise<Response> {
  const response = await fetch(url, accept ? { headers: { Accept: accept } } : {})
  if (!response.ok) throw new Error(`${url} returned ${response.status}`)
  return response
}

/** Skills index pinned to the current appwrite/skills commit, with sha256 digests of each SKILL.md. */
async function buildAgentSkillsIndex(): Promise<string> {
  const document = buildAgentSkillsDiscoveryDocument()
  let commit: string
  try {
    commit = (
      await (
        await fetchOk(
          'https://api.github.com/repos/appwrite/skills/commits/main',
          'application/vnd.github.sha',
        )
      ).text()
    ).trim()
  } catch (error) {
    console.warn(`Agent skills index published without digests: ${String(error)}`)
    return serializeDiscoveryJson(document)
  }

  const skills = await Promise.all(
    document.skills.map(async (skill) => {
      const url = skill.url.replace('/skills/main/', `/skills/${commit}/`)
      try {
        const bytes = await (await fetchOk(url)).arrayBuffer()
        const digest = createHash('sha256').update(new Uint8Array(bytes)).digest('hex')
        return { ...skill, url, digest: `sha256:${digest}` }
      } catch (error) {
        console.warn(`Skill ${skill.name} published without a digest: ${String(error)}`)
        return skill
      }
    }),
  )
  return serializeDiscoveryJson({ ...document, skills })
}

async function buildExportFiles(): Promise<ExportFile[]> {
  const { blog, changelog, integrations } = await collectContentMeta()
  const alternatives = getAllAlternativeLlmsMeta()
  const llmsFullTxt = await generateLlmsFullTxt()

  // Unlaunched comparisons get no prebuilt export, so nothing ships before launch.
  const alternativeMarkdownExports: ExportFile[] = getListedAlternativeIds().map((id) => ({
    relativePath: `alternative-to/${id}.md`,
    contents: buildAlternativeMarkdownExport(id, SITE_ORIGIN),
  }))

  return [
    {
      relativePath: 'llms.txt',
      contents: buildAppwriteLlmsTxt(
        {
          docs: DOCS_PAGES.map((page) => ({
            slug: page.slug,
            title: page.title,
            description: page.description,
          })),
          integrations,
          blog,
          changelog,
          alternatives,
        },
        SITE_ORIGIN,
      ),
    },
    {
      relativePath: 'llms-full.txt',
      contents: llmsFullTxt,
    },
    {
      relativePath: 'docs/llms.txt',
      contents: buildDocsLlmsTxt(DOCS_PAGES, SITE_ORIGIN),
    },
    {
      relativePath: 'docs.md',
      contents: buildDocsMarkdownIndex(DOCS_PAGES, SITE_ORIGIN),
    },
    {
      relativePath: 'setup.md',
      contents: generateAgentSetupMarkdown(),
    },
    {
      relativePath: 'blog.md',
      contents: buildBlogMarkdownIndex(blog, SITE_ORIGIN),
    },
    {
      relativePath: 'blog/llms.txt',
      contents: buildBlogMarkdownIndex(blog, SITE_ORIGIN),
    },
    {
      relativePath: 'changelog.md',
      contents: buildChangelogMarkdownIndex(changelog, SITE_ORIGIN),
    },
    {
      relativePath: 'integrations.md',
      contents: buildIntegrationsMarkdownIndex(integrations, SITE_ORIGIN),
    },
    {
      relativePath: 'alternative-to.md',
      contents: buildAlternativesMarkdownIndex(alternatives, SITE_ORIGIN),
    },
    ...alternativeMarkdownExports,
    {
      relativePath: '.well-known/mcp/server-card.json',
      contents: serializeDiscoveryJson(buildMcpServerCard(SITE_ORIGIN)),
    },
    {
      relativePath: '.well-known/mcp/docs/server-card.json',
      contents: serializeDiscoveryJson(buildMcpDocsServerCard(SITE_ORIGIN)),
    },
    {
      relativePath: '.well-known/ard.json',
      contents: serializeDiscoveryJson(buildArdDocument(SITE_ORIGIN)),
    },
    {
      relativePath: '.well-known/ai-catalog.json',
      contents: serializeDiscoveryJson(buildAiCatalogDocument(SITE_ORIGIN)),
    },
    {
      relativePath: '.well-known/agent-skills/index.json',
      contents: await buildAgentSkillsIndex(),
    },
    {
      relativePath: 'for-agents.md',
      contents: buildForAgentsMarkdown(SITE_ORIGIN),
    },
    // zero.md is served by its route behind the `zero` feature until Zero launches.
    {
      relativePath: 'pricing.md',
      contents: buildPricingMarkdown(SITE_ORIGIN),
    },
    {
      relativePath: 'auth.md',
      contents: buildAuthMarkdown(SITE_ORIGIN),
    },
    {
      relativePath: 'robots.txt',
      contents: getProductionRobotsTxt(),
    },
  ]
}

async function buildMarkdownTwins(clientDir: string): Promise<ExportFile[]> {
  const twins: ExportFile[] = []
  for (const page of MARKDOWN_TWIN_PAGES) {
    const segment = page.slice(1)
    const subfolderHtml = join(clientDir, segment, 'index.html')
    const flatHtml = join(clientDir, `${segment}.html`)
    const html = existsSync(subfolderHtml) ? subfolderHtml : flatHtml
    if (!existsSync(html)) continue
    twins.push({
      relativePath: `${segment}.md`,
      contents: pageHtmlToMarkdown(
        await readFile(html, 'utf-8'),
        SITE_ORIGIN,
        page,
      ),
    })
  }
  return twins
}

async function writeExports(outputDir: string, files: ExportFile[]) {
  await Promise.all(
    files.map(async (file) => {
      const filepath = join(outputDir, file.relativePath)
      await mkdir(dirname(filepath), { recursive: true })
      await writeFile(filepath, file.contents, 'utf-8')
    }),
  )
}

async function main() {
  await mkdir(PUBLIC_DIR, { recursive: true })

  const files = await buildExportFiles()

  // This script runs after `vite build` (which copies public/ into dist/client),
  // so write into dist/client too; otherwise a clean build would never contain
  // the exports and production would always fall back to runtime generation.
  const outputDirs = [PUBLIC_DIR]
  const clientDir = join(VIBES_ROOT, 'dist', 'client')
  if (existsSync(clientDir)) outputDirs.push(clientDir)

  await Promise.all(outputDirs.map((dir) => writeExports(dir, files)))

  // Twins of prerendered marketing pages exist only once vite has built the HTML.
  const twins = await buildMarkdownTwins(clientDir)
  await writeExports(clientDir, twins)
  files.push(...twins)

  console.log(
    `Generated ${files.map((file) => file.relativePath).join(', ')}`,
  )
}

main().catch((err) => {
  console.error(err)
  process.exit(1)
})

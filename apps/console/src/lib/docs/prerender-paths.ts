import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const packageRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '../../..',
)

const docsContentDirectory = path.join(packageRoot, 'src/content/docs')

/** Static docs landing routes outside `src/content/docs/<slug>/index.markdoc`. */
const DOCS_INDEX_PATHS = [
  '/docs',
  '/docs/quick-starts',
  '/docs/tutorials',
] as const

/**
 * Markdoc directories whose URLs redirect in `routes/docs/$.tsx` or
 * `legacy-redirects.ts`. Kept out of build-time prerendering so `failOnError`
 * never trips on redirect responses. Verified against `getDocsRedirectTarget`
 * in unit tests.
 */
const DOCS_REDIRECTED_SLUGS = new Set([
  'references',
  'references/quick-start',
  'tooling/ai/assistant',
  'tooling/arena',
])

function isAgentDocsSlug(slug: string): boolean {
  return slug === 'products/agent' || slug.startsWith('products/agent/')
}

function isReferencesDocsSlug(slug: string): boolean {
  return slug === 'references' || slug.startsWith('references/')
}

function isExcludedDocsSlug(slug: string): boolean {
  return (
    !slug ||
    DOCS_REDIRECTED_SLUGS.has(slug) ||
    isAgentDocsSlug(slug) ||
    isReferencesDocsSlug(slug)
  )
}

function readDocsSlugsFromSource(directory: string, baseDir: string): string[] {
  if (!fs.existsSync(directory)) return []

  const slugs: string[] = []
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const fullPath = path.join(directory, entry.name)
    if (entry.isDirectory()) {
      slugs.push(...readDocsSlugsFromSource(fullPath, baseDir))
    } else if (entry.name === 'index.markdoc') {
      const relative = path
        .relative(baseDir, directory)
        .split(path.sep)
        .join('/')
      if (relative && !isExcludedDocsSlug(relative)) {
        slugs.push(relative)
      }
    }
  }

  return slugs
}

function readDocsPathsFromClientDirectory(
  directory: string,
  docsRoot: string,
): string[] {
  if (!fs.existsSync(directory)) return []

  const paths = new Set<string>()
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const fullPath = path.join(directory, entry.name)
    if (entry.isDirectory()) {
      for (const nested of readDocsPathsFromClientDirectory(fullPath, docsRoot)) {
        paths.add(nested)
      }
    } else if (entry.isFile() && entry.name === 'index.html') {
      const relative = path
        .relative(docsRoot, directory)
        .split(path.sep)
        .join('/')
      paths.add(relative ? `/docs/${relative}` : '/docs')
    } else if (entry.isFile() && entry.name.endsWith('.html')) {
      const relative = path
        .relative(docsRoot, fullPath)
        .split(path.sep)
        .join('/')
        .replace(/\.html$/, '')
      if (relative) {
        paths.add(`/docs/${relative}`)
      }
    }
  }

  return [...paths].sort()
}

/** Build-time docs paths from source markdoc files (excludes API references and redirected/hidden slugs). */
export function getDocsPrerenderPaths(): string[] {
  const slugs = readDocsSlugsFromSource(
    docsContentDirectory,
    docsContentDirectory,
  ).sort()

  return [
    ...new Set([
      ...DOCS_INDEX_PATHS,
      ...slugs.map((slug) => `/docs/${slug}`),
    ]),
  ]
}

/** Runtime docs paths discovered from prerendered client HTML output. */
export function getDocsPrerenderPathsFromClient(
  clientDirectory: string,
): string[] {
  const docsRoot = path.join(clientDirectory, 'docs')
  return readDocsPathsFromClientDirectory(docsRoot, docsRoot)
}

export function isDocsPrerenderPath(pathname: string): boolean {
  const normalized = pathname.replace(/\/+$/, '') || '/'
  if (normalized === '/docs') return true
  if (!normalized.startsWith('/docs/')) return false
  if (normalized.endsWith('.md') || normalized.endsWith('.txt')) return false
  const slug = normalized.slice('/docs/'.length)
  return !isExcludedDocsSlug(slug)
}

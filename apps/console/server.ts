/**
 * TanStack Start Production Server with Bun
 *
 * A high-performance production server for TanStack Start applications that
 * implements intelligent static asset loading with configurable memory management.
 *
 * Features:
 * - Hybrid loading strategy (preload small files, serve large files on-demand)
 * - Configurable file filtering with include/exclude patterns
 * - Memory-efficient response generation
 * - Production-ready caching headers
 *
 * Environment Variables:
 *
 * PORT (number)
 *   - Server port number
 *   - Default: 3000
 *
 * ASSET_PRELOAD_MAX_SIZE (number)
 *   - Maximum file size in bytes to preload into memory
 *   - Files larger than this will be served on-demand from disk
 *   - Default: 1572864 (1.5MB)
 *   - Example: ASSET_PRELOAD_MAX_SIZE=1572864 (1.5MB)
 *
 * ASSET_PRELOAD_INCLUDE_PATTERNS (string)
 *   - Comma-separated list of glob patterns for files to include
 *   - Only matching files are eligible for preloading
 *   - Patterns are matched against filenames only, not full paths
 *   - Default: *.js,*.mjs,*.css,*.woff2,*.woff,*.wasm
 *   - Example: ASSET_PRELOAD_INCLUDE_PATTERNS="*.js,*.css,*.woff2"
 *
 * ASSET_PRELOAD_EXCLUDE_PATTERNS (string)
 *   - Comma-separated list of glob patterns for files to exclude
 *   - Applied after include patterns
 *   - Patterns are matched against filenames only, not full paths
 *   - Default: *.map
 *   - Example: ASSET_PRELOAD_EXCLUDE_PATTERNS="*.map,*.txt"
 *
 * ASSET_PRELOAD_VERBOSE_LOGGING (boolean)
 *   - Enable detailed logging of loaded and skipped files
 *   - Default: false
 *   - Set to "true" to enable verbose output
 *
 * ASSET_PRELOAD_ENABLE_ETAG (boolean)
 *   - Enable ETag generation for preloaded assets
 *   - Default: true
 *   - Set to "false" to disable ETag support
 *
 * ASSET_PRELOAD_ENABLE_GZIP (boolean)
 *   - Enable Gzip compression for eligible assets
 *   - Default: true
 *   - Set to "false" to disable Gzip compression
 *
 * ASSET_PRELOAD_GZIP_MIN_SIZE (number)
 *   - Minimum file size in bytes required for Gzip compression
 *   - Files smaller than this will not be compressed
 *   - Default: 1024 (1KB)
 *
 * ASSET_PRELOAD_GZIP_MIME_TYPES (string)
 *   - Comma-separated list of MIME types eligible for Gzip compression
 *   - Supports partial matching for types ending with "/"
 *   - Default: text/,application/javascript,application/json,application/xml,image/svg+xml
 *
 * Usage:
 *   bun run server.ts
 */

import path from 'node:path'
// Keep this import first among local modules so Sentry is ready when this file
// is started without `--preload` (preload is still required to catch failures
// in sibling static imports below).
import {
  captureServerException,
  flushSentryServer,
} from './src/lib/sentry/init-server.ts'
import {
  getAllMarketingPrerenderPaths,
  getMarketingPrerenderHtmlFileCandidates,
} from './src/lib/marketing/marketing-build-paths.ts'
import { getInitPrerenderHtmlFileCandidates } from './src/lib/init/init-prerender-paths.ts'
import { classifyAgentUserAgent } from './src/lib/agent-user-agent.ts'
import {
  MARKDOWN_TWIN_PAGES,
  markdownTwinPage,
} from './src/lib/seo/markdown-twins.ts'
import { isThreadsRoutePath } from './src/lib/threads/prerender-paths.ts'
import {
  isLegacyConsolePath,
  rewriteLegacyConsolePath,
} from './src/lib/legacy-console-path.ts'
import {
  injectRuntimeConfigIntoHtml,
  isSelfHostedConsoleProfile,
  readRuntimeConfigFromEnv,
  serializeRuntimeConfig,
  shouldWarnAboutMissingAppwriteEndpoint,
} from './src/lib/runtime-config-shared.ts'
import {
  applyNoIndexResponseHeaders,
  getCanonicalHostRedirectResponse,
  getRequestHostFromHeaders,
  isSeoIndexableHost,
} from './src/lib/seo/indexing.ts'
import {
  APPWRITE_AI_CATALOG_PATH,
  APPWRITE_ARD_PATH,
  ARD_CONTENT_TYPE,
  APPWRITE_AGENT_SKILLS_DISCOVERY_PATH,
  APPWRITE_MCP_DOCS_SERVER_CARD_PATH,
  APPWRITE_MCP_SERVER_CARD_PATH,
  DISCOVERY_CORS_HEADERS,
  MCP_SERVER_CARD_CONTENT_TYPE,
  buildAgentSkillsDiscoveryDocument,
  buildAiCatalogDocument,
  buildArdDocument,
  buildMcpDocsServerCard,
  buildMcpServerCard,
  serializeDiscoveryJson,
} from './src/lib/seo/agent-discovery.ts'
import { applyFrameDenyHeaders } from './src/lib/security/frame-headers.ts'
import {
  CHANGE_PASSWORD_WELL_KNOWN_PATH,
  HTTP_STATUS_RELIABILITY_WELL_KNOWN_PATH,
  wellKnownChangePasswordResponse,
} from './src/lib/seo/change-password-url.ts'
import {
  APPLE_APP_SITE_ASSOCIATION_WELL_KNOWN_PATH,
  wellKnownAppleAppSiteAssociationResponse,
} from './src/lib/seo/apple-app-site-association.ts'
import {
  SECURITY_TXT_WELL_KNOWN_PATH,
  wellKnownSecurityTxtResponse,
} from './src/lib/seo/security-txt.ts'
import { trackServerPageview } from './src/lib/server-analytics.ts'
import {
  injectSsrVisitorCountryIntoHtml,
  resolveVisitorCountryFromRequest,
} from './src/lib/visitor-country-shared.ts'
import { hasConsoleSessionCookieFromHeader } from './src/lib/console-session-cookie.ts'
import {
  MARKETING_PAGE_PATHS,
  normalizeMarketingPath,
} from './src/lib/marketing/marketing-page-paths.ts'

// Configuration
const SERVER_PORT = Number(process.env.PORT ?? 3000)
const CLIENT_DIRECTORY = './dist/client'
const SERVER_ENTRY_POINT = './dist/server/server.js'

// Public runtime config, read once from the process env (constant per process)
// and stamped into every HTML response in place of the build-time placeholder -
// see src/lib/runtime-config-shared.ts and src/routes/__root.tsx.
const RUNTIME_CONFIG = readRuntimeConfigFromEnv(process.env)
const RUNTIME_CONFIG_JSON = serializeRuntimeConfig(RUNTIME_CONFIG)
const SELF_HOSTED_PROFILE = isSelfHostedConsoleProfile(
  RUNTIME_CONFIG.consoleProfile,
)
const PRE_LAUNCH_ENABLED = ['true', '1', 'enabled'].includes(
  RUNTIME_CONFIG.preLaunch.toLowerCase(),
)
const BLOG_DRAFTS_ENABLED = ['true', '1', 'enabled'].includes(
  RUNTIME_CONFIG.blogDrafts.toLowerCase(),
)
const PRE_LAUNCH_PRERENDER_ALLOWED = new Set([
  '/init',
  '/privacy',
  '/terms',
  '/cookies',
])
const MARKDOWN_TWIN_PAGE_SET = new Set<string>(MARKDOWN_TWIN_PAGES)
const PUBLIC_MARKETING_PATH_SET = new Set<string>([
  '/',
  '/init',
  ...MARKETING_PAGE_PATHS,
])

function isPublicMarketingHtmlPath(pathname: string): boolean {
  const normalized = normalizeMarketingPath(pathname)
  if (PUBLIC_MARKETING_PATH_SET.has(normalized)) return true
  if (normalized === '/docs' || normalized.startsWith('/docs/')) return true
  if (normalized === '/blog' || normalized.startsWith('/blog/')) return true
  if (normalized === '/changelog' || normalized.startsWith('/changelog/')) return true
  if (normalized === '/threads' || normalized.startsWith('/threads/')) return true
  if (normalized.startsWith('/products/')) return true
  if (normalized.startsWith('/alternative-to/')) return true
  if (normalized.startsWith('/integrations/')) return true
  if (normalized.startsWith('/init/')) return true
  return false
}

function hasPersonalizedRequestCookie(cookieHeader: string | null): boolean {
  if (!cookieHeader) return false
  return (
    hasConsoleSessionCookieFromHeader(cookieHeader) ||
    cookieHeader.includes('debug_console_profile=') ||
    cookieHeader.includes('debug_locale_country=')
  )
}

/**
 * Public guest marketing/blog/product/docs HTML is visitor-independent when no
 * session or debug cookies are present, so CDN edges (Cloudflare) can cache it
 * while browsers still revalidate on deploys (`max-age=0, must-revalidate`).
 */
function isPublicCacheableHtmlRequest(
  req: Request,
  status: number,
): boolean {
  if (status !== 200) return false
  if (req.method !== 'GET' && req.method !== 'HEAD') return false
  if (SELF_HOSTED_PROFILE || PRE_LAUNCH_ENABLED || BLOG_DRAFTS_ENABLED) {
    return false
  }
  if (hasPersonalizedRequestCookie(req.headers.get('cookie'))) return false

  let url: URL
  try {
    url = new URL(req.url)
  } catch {
    return false
  }
  if (!isPublicMarketingHtmlPath(url.pathname)) return false
  // Blog index with dynamic search/category filters stays uncached at the edge.
  if (
    isBlogIndexOrPaginationPath(url.pathname) &&
    (url.searchParams.has('search') || url.searchParams.has('category'))
  ) {
    return false
  }
  // Markdown twin pages vary by agent User-Agent; keep edge cache safe by
  // skipping CDN caching when an AI agent UA requests them.
  if (
    MARKDOWN_TWIN_PAGE_SET.has(normalizeMarketingPath(url.pathname)) &&
    classifyAgentUserAgent(req.headers.get('user-agent')).kind === 'agent'
  ) {
    return false
  }
  return true
}

const PUBLIC_HTML_CACHE_HEADERS = {
  'Cache-Control': 'public, max-age=0, must-revalidate',
  'CDN-Cache-Control': 'public, s-maxage=300, stale-while-revalidate=86400',
  'Cloudflare-CDN-Cache-Control':
    'public, s-maxage=300, stale-while-revalidate=86400',
  Vary: 'Accept-Encoding',
} as const

function getOnDemandStaticCacheHeaders(
  route: string,
  req: Request,
): Record<string, string> {
  if (route.startsWith('/assets/')) {
    return { 'Cache-Control': 'public, max-age=31536000, immutable' }
  }
  if (
    route.startsWith('/images/') ||
    route.startsWith('/icons/') ||
    route.startsWith('/fonts/') ||
    route.startsWith('/videos/')
  ) {
    try {
      if (new URL(req.url).searchParams.has('v')) {
        return { 'Cache-Control': 'public, max-age=31536000, immutable' }
      }
    } catch {
      // Ignore malformed URLs and fall back to the unversioned media TTLs.
    }
    return {
      'Cache-Control': 'public, max-age=86400, stale-while-revalidate=86400',
      'CDN-Cache-Control':
        'public, s-maxage=2592000, stale-while-revalidate=86400',
      'Cloudflare-CDN-Cache-Control':
        'public, s-maxage=2592000, stale-while-revalidate=86400',
    }
  }
  return { 'Cache-Control': 'public, max-age=3600' }
}

function isBlogIndexOrPaginationPath(urlPath: string): boolean {
  if (urlPath === '/blog') return true
  if (!urlPath.startsWith('/blog/')) return false
  const segment = urlPath.slice('/blog/'.length)
  if (!segment) return false
  for (let i = 0; i < segment.length; i++) {
    const code = segment.charCodeAt(i)
    if (code < 48 || code > 57) return false
  }
  return true
}

function shouldBypassPrerenderedMarketingRoute(
  req: Request,
  urlPath: string,
): boolean {
  if (req.method !== 'GET' && req.method !== 'HEAD') return true
  if (SELF_HOSTED_PROFILE) return true
  if (PRE_LAUNCH_ENABLED && !PRE_LAUNCH_PRERENDER_ALLOWED.has(urlPath)) {
    return true
  }
  if ((req.headers.get('cookie') ?? '').includes('debug_console_profile=')) {
    return true
  }
  if (isBlogIndexOrPaginationPath(urlPath)) {
    if (BLOG_DRAFTS_ENABLED) return true
    try {
      const params = new URL(req.url).searchParams
      if (params.has('search') || params.has('category')) return true
    } catch {
      return true
    }
  }
  if (
    MARKDOWN_TWIN_PAGE_SET.has(urlPath) &&
    classifyAgentUserAgent(req.headers.get('user-agent')).kind === 'agent'
  ) {
    return true
  }
  return false
}

function shouldBypassPrerenderedInitRoute(req: Request): boolean {
  if (req.method !== 'GET' && req.method !== 'HEAD') return true
  return (req.headers.get('cookie') ?? '').includes('debug_console_profile=')
}

async function resolveFirstExistingFile(
  clientDirectory: string,
  candidates: readonly string[],
): Promise<{ filepath: string; file: ReturnType<typeof Bun.file> } | null> {
  for (const candidate of candidates) {
    const filepath = path.join(clientDirectory, candidate)
    const file = Bun.file(filepath)
    if (await file.exists()) {
      return { filepath, file }
    }
  }
  return null
}

function respondWithPrerenderedHtml(
  req: Request,
  html: string,
): Response {
  const res = htmlResponse(req, html, {
    'Content-Type': 'text/html; charset=utf-8',
  })
  if (req.method === 'HEAD') {
    return new Response(null, {
      status: res.status,
      statusText: res.statusText,
      headers: res.headers,
    })
  }
  return res
}

function injectRuntimeConfig(html: string): string {
  return injectRuntimeConfigIntoHtml(html, RUNTIME_CONFIG_JSON)
}

function injectDocumentHtml(
  req: Request,
  html: string,
  cacheablePublic: boolean,
): string {
  const withConfig = injectRuntimeConfig(html)
  // Keep public CDN-cacheable HTML visitor-independent so edge caches never
  // stamp one visitor's CF-IPCountry into HTML served to another visitor.
  if (cacheablePublic) {
    return injectSsrVisitorCountryIntoHtml(withConfig, null)
  }
  return injectSsrVisitorCountryIntoHtml(
    withConfig,
    resolveVisitorCountryFromRequest(req),
  )
}

function isIndexableRequest(req: Request): boolean {
  return isSeoIndexableHost(getRequestHostFromHeaders(req.headers, req.url))
}

function withSeoIndexingHeaders(req: Request, response: Response): Response {
  if (isIndexableRequest(req)) return response

  const headers = applyNoIndexResponseHeaders(response.headers)
  headers.delete('content-length')
  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  })
}

function discoveryExportResponse(
  req: Request,
  body: string,
  contentType: string,
): Response {
  trackServerPageview(req, { format: 'json' })
  return new Response(body, {
    headers: {
      'Content-Type': contentType,
      'Cache-Control': 'public, max-age=3600',
      ...DISCOVERY_CORS_HEADERS,
    },
  })
}

async function readClientExportOrFallback(
  relativePath: string,
  fallback: () => string,
): Promise<string> {
  const filepath = path.join(CLIENT_DIRECTORY, relativePath)
  try {
    const file = Bun.file(filepath)
    if (await file.exists()) {
      return await file.text()
    }
  } catch {
    // Fall through to runtime generation.
  }
  return fallback()
}

function htmlResponse(
  req: Request,
  html: string,
  headers: HeadersInit,
  status: number = 200,
  statusText?: string,
): Response {
  // Prerendered HTML (/init, marketing pages) is served from Bun routes and
  // never reaches TanStack host-canonical middleware.
  const canonicalRedirect = getCanonicalHostRedirectResponse(req)
  if (canonicalRedirect) return canonicalRedirect

  const responseHeaders = new Headers(headers)
  // Runtime config injection changes the body length.
  responseHeaders.delete('content-length')
  const cacheablePublic = isPublicCacheableHtmlRequest(req, status)
  if (cacheablePublic) {
    responseHeaders.set('Cache-Control', PUBLIC_HTML_CACHE_HEADERS['Cache-Control'])
    responseHeaders.set(
      'CDN-Cache-Control',
      PUBLIC_HTML_CACHE_HEADERS['CDN-Cache-Control'],
    )
    responseHeaders.set(
      'Cloudflare-CDN-Cache-Control',
      PUBLIC_HTML_CACHE_HEADERS['Cloudflare-CDN-Cache-Control'],
    )
    if (!responseHeaders.has('vary')) {
      responseHeaders.set('Vary', PUBLIC_HTML_CACHE_HEADERS.Vary)
    }
  } else if (!responseHeaders.has('cache-control')) {
    responseHeaders.set('Cache-Control', 'private, no-store')
  }
  // Auth screens refuse to render inside another site's frame (clickjacking).
  applyFrameDenyHeaders(responseHeaders, new URL(req.url).pathname)

  return withSeoIndexingHeaders(
    req,
    new Response(injectDocumentHtml(req, html, cacheablePublic), {
      headers: responseHeaders,
      status,
      statusText,
    }),
  )
}

// Logging utilities for professional output
const log = {
  info: (message: string) => {
    console.log(`[INFO] ${message}`)
  },
  success: (message: string) => {
    console.log(`[SUCCESS] ${message}`)
  },
  warning: (message: string) => {
    console.log(`[WARNING] ${message}`)
  },
  error: (message: string) => {
    console.log(`[ERROR] ${message}`)
  },
  header: (message: string) => {
    console.log(`\n${message}\n`)
  },
}

if (
  shouldWarnAboutMissingAppwriteEndpoint(
    RUNTIME_CONFIG,
    process.env.APPWRITE_ENDPOINT_SAME_ORIGIN ?? '',
  )
) {
  log.warning(
    'VITE_APPWRITE_ENDPOINT (or APPWRITE_ENDPOINT) is not set; the browser will use the cloud default or the current host for self-hosted.',
  )
}

// Preloading configuration from environment variables
const MAX_PRELOAD_BYTES = Number(
  process.env.ASSET_PRELOAD_MAX_SIZE ?? 1536 * 1024, // 1.5MB default
)

// Default to hashed JS/CSS/fonts only. Without include patterns every file under
// 5MB was preloaded (~120MB+ of images/fonts/maps) and OOMed small containers.
const DEFAULT_PRELOAD_INCLUDE_PATTERNS =
  '*.js,*.mjs,*.css,*.woff2,*.woff,*.wasm'
const DEFAULT_PRELOAD_EXCLUDE_PATTERNS = '*.map'

// Parse comma-separated include patterns
const INCLUDE_PATTERNS = (
  process.env.ASSET_PRELOAD_INCLUDE_PATTERNS ?? DEFAULT_PRELOAD_INCLUDE_PATTERNS
)
  .split(',')
  .map((s) => s.trim())
  .filter(Boolean)
  .map((pattern: string) => convertGlobToRegExp(pattern))

// Parse comma-separated exclude patterns
const EXCLUDE_PATTERNS = [
  convertGlobToRegExp('*.html'),
  ...(process.env.ASSET_PRELOAD_EXCLUDE_PATTERNS ?? DEFAULT_PRELOAD_EXCLUDE_PATTERNS)
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean)
    .map((pattern: string) => convertGlobToRegExp(pattern)),
]

/**
 * llms exports must never be registered as static routes (neither preloaded
 * nor on-demand); requests fall through to the TanStack route, which serves
 * the same prebuilt file with the right Content-Type and records a
 * server-side pageview.
 */
/**
 * Text / markdown / robots / discovery exports owned by TanStack or explicit
 * Bun handlers so they get the correct Content-Type, CORS, and server-side
 * Plausible pageviews. Never register these as plain Bun static routes.
 */
function isServerTrackedExportFile(relativePath: string): boolean {
  const normalized = relativePath.split(/[/\\]/).join('/')
  return (
    normalized === 'llms.txt' ||
    normalized === 'llms-full.txt' ||
    normalized === 'docs/llms.txt' ||
    normalized === 'docs.md' ||
    normalized === 'setup.md' ||
    normalized === 'blog.md' ||
    normalized === 'blog/llms.txt' ||
    normalized === 'changelog.md' ||
    normalized === 'integrations.md' ||
    normalized === 'robots.txt' ||
    normalized === 'sitemap.xml' ||
    normalized === '.well-known/mcp/server-card.json' ||
    normalized === '.well-known/mcp/docs/server-card.json' ||
    normalized === '.well-known/ard.json' ||
    normalized === '.well-known/ai-catalog.json' ||
    normalized === '.well-known/agent-skills/index.json' ||
    markdownTwinPage(`/${normalized}`) !== null
  )
}

// Verbose logging flag
const VERBOSE = process.env.ASSET_PRELOAD_VERBOSE_LOGGING === 'true'

// Optional ETag feature
const ENABLE_ETAG = (process.env.ASSET_PRELOAD_ENABLE_ETAG ?? 'true') === 'true'

// Optional Gzip feature
const ENABLE_GZIP = (process.env.ASSET_PRELOAD_ENABLE_GZIP ?? 'true') === 'true'
const GZIP_MIN_BYTES = Number(process.env.ASSET_PRELOAD_GZIP_MIN_SIZE ?? 1024) // 1KB
const GZIP_TYPES = (
  process.env.ASSET_PRELOAD_GZIP_MIME_TYPES ??
  'text/,application/javascript,application/json,application/xml,image/svg+xml'
)
  .split(',')
  .map((v) => v.trim())
  .filter(Boolean)

/**
 * Convert a simple glob pattern to a regular expression
 * Supports * wildcard for matching any characters
 */
function convertGlobToRegExp(globPattern: string): RegExp {
  // Escape regex special chars except *, then replace * with .*
  const escapedPattern = globPattern
    .replace(/[-/\\^$+?.()|[\]{}]/g, '\\$&')
    .replace(/\*/g, '.*')
  return new RegExp(`^${escapedPattern}$`, 'i')
}

/**
 * Compute ETag for a given data buffer
 */
function computeEtag(data: Uint8Array): string {
  const hash = Bun.hash(data)
  return `W/"${hash.toString(16)}-${data.byteLength.toString()}"`
}

/**
 * Metadata for preloaded static assets
 */
interface AssetMetadata {
  route: string
  size: number
  type: string
}

/**
 * In-memory asset with ETag and Gzip support
 */
interface InMemoryAsset {
  raw: Uint8Array
  gz?: Uint8Array
  etag?: string
  type: string
  immutable: boolean
  size: number
}

/**
 * Result of static asset preloading process
 */
interface PreloadResult {
  routes: Record<string, (req: Request) => Response | Promise<Response>>
  loaded: AssetMetadata[]
  skipped: AssetMetadata[]
}

/**
 * Check if a file is eligible for preloading based on configured patterns
 */
function isFileEligibleForPreloading(relativePath: string): boolean {
  const normalized = relativePath.split(/[/\\]/).join('/')
  const fileName = normalized.split('/').pop() ?? normalized

  if (fileName.endsWith('.html')) {
    return false
  }

  // If include patterns are specified, file must match at least one
  if (INCLUDE_PATTERNS.length > 0) {
    if (!INCLUDE_PATTERNS.some((pattern) => pattern.test(fileName))) {
      return false
    }
  }

  // If exclude patterns are specified, file must not match any
  if (EXCLUDE_PATTERNS.some((pattern) => pattern.test(fileName))) {
    return false
  }

  return true
}

/** Thread pages are SSR-only; skip stale prerender HTML under dist/client/threads. */
function isAccidentalThreadStaticHtml(relativePath: string): boolean {
  const normalized = relativePath.split(/[/\\]/).join('/')
  if (!normalized.startsWith('threads/') || !normalized.endsWith('.html')) {
    return false
  }

  const routePath = `/${normalized.replace(/(?:\/index)?\.html$/, '')}`
  return isThreadsRoutePath(routePath)
}

/**
 * Check if a MIME type is compressible
 */
function isMimeTypeCompressible(mimeType: string): boolean {
  return GZIP_TYPES.some((type) =>
    type.endsWith('/') ? mimeType.startsWith(type) : mimeType === type,
  )
}

/**
 * Conditionally compress data based on size and MIME type
 */
function compressDataIfAppropriate(
  data: Uint8Array,
  mimeType: string,
): Uint8Array | undefined {
  if (!ENABLE_GZIP) return undefined
  if (data.byteLength < GZIP_MIN_BYTES) return undefined
  if (!isMimeTypeCompressible(mimeType)) return undefined
  try {
    return Bun.gzipSync(data.buffer as ArrayBuffer)
  } catch {
    return undefined
  }
}

/**
 * Create response handler function with ETag and Gzip support
 */
function createResponseHandler(
  asset: InMemoryAsset,
): (req: Request) => Response {
  return (req: Request) => {
    const headers: Record<string, string> = {
      'Content-Type': asset.type,
      'Cache-Control': asset.immutable
        ? 'public, max-age=31536000, immutable'
        : 'public, max-age=3600',
    }

    if (ENABLE_ETAG && asset.etag) {
      const ifNone = req.headers.get('if-none-match')
      if (ifNone && ifNone === asset.etag) {
        return new Response(null, {
          status: 304,
          headers: { ETag: asset.etag },
        })
      }
      headers.ETag = asset.etag
    }

    if (
      ENABLE_GZIP &&
      asset.gz &&
      req.headers.get('accept-encoding')?.includes('gzip')
    ) {
      headers['Content-Encoding'] = 'gzip'
      headers['Content-Length'] = String(asset.gz.byteLength)
      const gzCopy = new Uint8Array(asset.gz)
      return new Response(gzCopy, { status: 200, headers })
    }

    headers['Content-Length'] = String(asset.raw.byteLength)
    const rawCopy = new Uint8Array(asset.raw)
    return new Response(rawCopy, { status: 200, headers })
  }
}

/**
 * Create composite glob pattern from include patterns
 */
/**
 * Always scan recursively; include/exclude patterns filter by filename in
 * isFileEligibleForPreloading (e.g. assets/index-abc123.js matches *.js).
 */
function createCompositeGlobPattern(): Bun.Glob {
  return new Bun.Glob('**/*')
}

/**
 * Initialize static routes with intelligent preloading strategy
 * Small files are loaded into memory, large files are served on-demand
 */
async function initializeStaticRoutes(
  clientDirectory: string,
  fallbackHandler: (req: Request) => Response | Promise<Response>,
): Promise<PreloadResult> {
  const routes: Record<string, (req: Request) => Response | Promise<Response>> =
    {}
  const loaded: AssetMetadata[] = []
  const skipped: AssetMetadata[] = []

  log.info(`Loading static assets from ${clientDirectory}...`)
  if (VERBOSE) {
    console.log(
      `Max preload size: ${(MAX_PRELOAD_BYTES / 1024 / 1024).toFixed(2)} MB`,
    )
    if (INCLUDE_PATTERNS.length > 0) {
      console.log(
        `Include patterns: ${process.env.ASSET_PRELOAD_INCLUDE_PATTERNS ?? ''}`,
      )
    }
    if (EXCLUDE_PATTERNS.length > 0) {
      console.log(
        `Exclude patterns: ${process.env.ASSET_PRELOAD_EXCLUDE_PATTERNS ?? ''}`,
      )
    }
  }

  let totalPreloadedBytes = 0

  try {
    const glob = createCompositeGlobPattern()
    for await (const relativePath of glob.scan({ cwd: clientDirectory })) {
      if (isAccidentalThreadStaticHtml(relativePath)) {
        continue
      }
      if (isServerTrackedExportFile(relativePath)) {
        continue
      }

      const filepath = path.join(clientDirectory, relativePath)
      const route = `/${relativePath.split(path.sep).join(path.posix.sep)}`

      try {
        // Get file metadata
        const file = Bun.file(filepath)

        // Skip missing files. Empty JS/CSS chunks can still be valid ES module
        // side-effect imports after tree-shaking (Rolldown sometimes emits a
        // 0-byte hashed file that other chunks import). Skipping them makes the
        // SPA fallback return HTML for /assets/*.js → MIME type errors in prod.
        if (!(await file.exists())) {
          continue
        }
        const isEmptyModuleAsset =
          file.size === 0 &&
          /\.(?:m?js|cjs|css|wasm)$/i.test(relativePath)
        if (file.size === 0 && !isEmptyModuleAsset) {
          continue
        }
        if (isEmptyModuleAsset) {
          log.warning(
            `Serving empty build asset ${route} (${file.size} bytes). Prefer fixing the empty chunk in the bundle.`,
          )
        }

        const metadata: AssetMetadata = {
          route,
          size: file.size,
          type: file.type || 'application/octet-stream',
        }

        // Determine if file should be preloaded
        const matchesPattern = isFileEligibleForPreloading(relativePath)
        const withinSizeLimit = file.size <= MAX_PRELOAD_BYTES

        if (matchesPattern && withinSizeLimit) {
          // Preload small files into memory with ETag and Gzip support
          const bytes = new Uint8Array(await file.arrayBuffer())
          const gz = compressDataIfAppropriate(bytes, metadata.type)
          const etag = ENABLE_ETAG ? computeEtag(bytes) : undefined
          const asset: InMemoryAsset = {
            raw: bytes,
            gz,
            etag,
            type: metadata.type,
            immutable: true,
            size: bytes.byteLength,
          }
          routes[route] = createResponseHandler(asset)

          loaded.push({ ...metadata, size: bytes.byteLength })
          totalPreloadedBytes += bytes.byteLength
        } else {
          // Serve large or filtered files on-demand. HTML documents get the
          // runtime config stamped in (prerendered pages would otherwise carry
          // build-time config frozen into window.__APP_CONFIG__).
          routes[route] = async (req: Request) => {
            if (metadata.type.includes('text/html')) {
              return htmlResponse(req, await Bun.file(filepath).text(), {
                'Content-Type': metadata.type,
              })
            }
            const fileOnDemand = Bun.file(filepath)
            return withSeoIndexingHeaders(
              req,
              new Response(fileOnDemand, {
                headers: {
                  'Content-Type': metadata.type,
                  ...getOnDemandStaticCacheHeaders(route, req),
                },
              }),
            )
          }

          skipped.push(metadata)
        }
      } catch (error: unknown) {
        if (error instanceof Error && error.name !== 'EISDIR') {
          log.error(`Failed to load ${filepath}: ${error.message}`)
        }
      }
    }

    // Serve prerendered marketing HTML at clean URLs (/home -> home/index.html).
    let prerenderedRouteCount = 0
    for (const urlPath of getAllMarketingPrerenderPaths(clientDirectory)) {
      const resolved = await resolveFirstExistingFile(
        clientDirectory,
        getMarketingPrerenderHtmlFileCandidates(urlPath),
      )
      if (!resolved) continue

      const { filepath, file } = resolved
      routes[urlPath] = async (req: Request) => {
        if (shouldBypassPrerenderedMarketingRoute(req, urlPath)) {
          return fallbackHandler(req)
        }
        return respondWithPrerenderedHtml(req, await Bun.file(filepath).text())
      }

      prerenderedRouteCount++
      skipped.push({
        route: urlPath,
        size: file.size,
        type: 'text/html; charset=utf-8',
      })
    }

    // Init is client-only but prerendered so production serves static HTML
    // (avoids root SSR memory growth under pre-launch traffic).
    const resolvedInit = await resolveFirstExistingFile(
      clientDirectory,
      getInitPrerenderHtmlFileCandidates('/init'),
    )
    if (resolvedInit) {
      const { filepath: initFilepath, file: initFile } = resolvedInit
      routes['/init'] = async (req: Request) => {
        if (shouldBypassPrerenderedInitRoute(req)) {
          return fallbackHandler(req)
        }
        return respondWithPrerenderedHtml(
          req,
          await Bun.file(initFilepath).text(),
        )
      }

      prerenderedRouteCount++
      skipped.push({
        route: '/init',
        size: initFile.size,
        type: 'text/html; charset=utf-8',
      })
    }

    if (prerenderedRouteCount > 0) {
      log.success(
        `Registered ${String(prerenderedRouteCount)} prerendered HTML clean-URL routes`,
      )
    }

    // Show detailed file overview only when verbose mode is enabled
    if (VERBOSE && (loaded.length > 0 || skipped.length > 0)) {
      const allFiles = [...loaded, ...skipped].sort((a, b) =>
        a.route.localeCompare(b.route),
      )

      // Calculate max path length for alignment
      const maxPathLength = Math.min(
        Math.max(...allFiles.map((f) => f.route.length)),
        60,
      )

      // Format file size with KB and actual gzip size
      const formatFileSize = (bytes: number, gzBytes?: number) => {
        const kb = bytes / 1000
        const sizeStr = kb < 100 ? kb.toFixed(2) : kb.toFixed(1)

        if (gzBytes !== undefined) {
          const gzKb = gzBytes / 1000
          const gzStr = gzKb < 100 ? gzKb.toFixed(2) : gzKb.toFixed(1)
          return {
            size: sizeStr,
            gzip: gzStr,
          }
        }

        // Rough gzip estimation (typically 30-70% compression) if no actual gzip data
        const gzipKb = kb * 0.35
        return {
          size: sizeStr,
          gzip: gzipKb < 100 ? gzipKb.toFixed(2) : gzipKb.toFixed(1),
        }
      }

      if (loaded.length > 0) {
        console.log('\n📁 Preloaded into memory:')
        console.log(
          'Path                                          │    Size │ Gzip Size',
        )
        loaded
          .sort((a, b) => a.route.localeCompare(b.route))
          .forEach((file) => {
            const { size, gzip } = formatFileSize(file.size)
            const paddedPath = file.route.padEnd(maxPathLength)
            const sizeStr = `${size.padStart(7)} kB`
            const gzipStr = `${gzip.padStart(7)} kB`
            console.log(`${paddedPath} │ ${sizeStr} │  ${gzipStr}`)
          })
      }

      if (skipped.length > 0) {
        console.log('\n💾 Served on-demand:')
        console.log(
          'Path                                          │    Size │ Gzip Size',
        )
        skipped
          .sort((a, b) => a.route.localeCompare(b.route))
          .forEach((file) => {
            const { size, gzip } = formatFileSize(file.size)
            const paddedPath = file.route.padEnd(maxPathLength)
            const sizeStr = `${size.padStart(7)} kB`
            const gzipStr = `${gzip.padStart(7)} kB`
            console.log(`${paddedPath} │ ${sizeStr} │  ${gzipStr}`)
          })
      }
    }

    // Show detailed verbose info if enabled
    if (VERBOSE) {
      if (loaded.length > 0 || skipped.length > 0) {
        const allFiles = [...loaded, ...skipped].sort((a, b) =>
          a.route.localeCompare(b.route),
        )
        console.log('\n📊 Detailed file information:')
        console.log(
          'Status       │ Path                            │ MIME Type                    │ Reason',
        )
        allFiles.forEach((file) => {
          const isPreloaded = loaded.includes(file)
          const status = isPreloaded ? 'MEMORY' : 'ON-DEMAND'
          const reason =
            !isPreloaded && file.size > MAX_PRELOAD_BYTES
              ? 'too large'
              : !isPreloaded
                ? 'filtered'
                : 'preloaded'
          const route =
            file.route.length > 30
              ? file.route.substring(0, 27) + '...'
              : file.route
          console.log(
            `${status.padEnd(12)} │ ${route.padEnd(30)} │ ${file.type.padEnd(28)} │ ${reason.padEnd(10)}`,
          )
        })
      } else {
        console.log('\n📊 No files found to display')
      }
    }

    // Log summary after the file list
    console.log() // Empty line for separation
    if (loaded.length > 0) {
      log.success(
        `Preloaded ${String(loaded.length)} files (${(totalPreloadedBytes / 1024 / 1024).toFixed(2)} MB) into memory`,
      )
    } else {
      log.info('No files preloaded into memory')
    }

    if (skipped.length > 0) {
      const tooLarge = skipped.filter((f) => f.size > MAX_PRELOAD_BYTES).length
      const filtered = skipped.length - tooLarge
      log.info(
        `${String(skipped.length)} files will be served on-demand (${String(tooLarge)} too large, ${String(filtered)} filtered)`,
      )
    }
  } catch (error) {
    log.error(
      `Failed to load static files from ${clientDirectory}: ${String(error)}`,
    )
    captureServerException(error, {
      source: 'static-routes-init',
      clientDirectory,
    })
  }

  return { routes, loaded, skipped }
}

/** Redirect pre-2.0 `/console/...` and typed-resource deep links to vibes routes. */
function redirectLegacyConsolePath(req: Request): Response {
  const url = new URL(req.url)
  const location =
    rewriteLegacyConsolePath(url.pathname, url.search) + url.search
  return new Response(null, {
    status: 302,
    headers: {
      Location: location,
      'Cache-Control': 'no-store',
    },
  })
}

function internalServerErrorResponse(): Response {
  const body = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1"/>
<title>Appwrite Console</title>
<link rel="icon" href="/favicon.svg" type="image/svg+xml"/>
<link rel="icon" href="/favicon-96x96.png" type="image/png" sizes="96x96"/>
<link rel="shortcut icon" href="/favicon.ico"/>
</head>
<body style="font-family:system-ui,sans-serif;margin:2rem">
<p>Internal Server Error</p>
</body>
</html>`
  return new Response(body, {
    status: 500,
    headers: { 'Content-Type': 'text/html; charset=utf-8' },
  })
}

/**
 * Initialize the server
 */
async function initializeServer() {
  log.header('Starting Production Server')

  // Load TanStack Start server handler
  let handler: { fetch: (request: Request) => Response | Promise<Response> }
  try {
    const serverModule = (await import(SERVER_ENTRY_POINT)) as {
      default: { fetch: (request: Request) => Response | Promise<Response> }
    }
    handler = serverModule.default
    log.success('TanStack Start application handler initialized')
  } catch (error) {
    log.error(`Failed to load server handler: ${String(error)}`)
    captureServerException(error, { source: 'server-handler-load' })
    await flushSentryServer()
    process.exit(1)
  }

  const handleSsrRequest = async (req: Request): Promise<Response> => {
    try {
      const canonicalRedirect = getCanonicalHostRedirectResponse(req)
      if (canonicalRedirect) return canonicalRedirect

      const url = new URL(req.url)
      // Missing hashed build assets must not fall through to the SPA HTML
      // shell. Browsers reject HTML as a module script (MIME type error),
      // and the client stale-chunk reload would otherwise loop forever.
      if (url.pathname.startsWith('/assets/')) {
        return new Response('Not Found', {
          status: 404,
          headers: {
            'Content-Type': 'text/plain; charset=utf-8',
            'Cache-Control': 'no-store',
          },
        })
      }

      // Incomplete strip-only redirects may land on /project-{region}-{id}/...
      // without the /console prefix - rewrite those before the SPA.
      if (isLegacyConsolePath(url.pathname)) {
        return redirectLegacyConsolePath(req)
      }

      const res = await handler.fetch(req)
      const contentType = res.headers.get('content-type') ?? ''
      if (!contentType.includes('text/html')) {
        return withSeoIndexingHeaders(req, res)
      }
      const html = await res.text()
      const headers = new Headers(res.headers)
      return htmlResponse(req, html, headers, res.status, res.statusText)
    } catch (error) {
      log.error(`Server handler error: ${String(error)}`)
      captureServerException(error, {
        source: 'server-handler-fetch',
        url: req.url,
        method: req.method,
      })
      return internalServerErrorResponse()
    }
  }

  // Build static routes with intelligent preloading
  const { routes: staticRoutes } = await initializeStaticRoutes(
    CLIENT_DIRECTORY,
    handleSsrRequest,
  )

  // Create Bun server
  const server = Bun.serve({
    port: SERVER_PORT,
    hostname: '::',
    idleTimeout: 0,
    routes: {
      // Liveness/readiness probe
      '/health': () =>
        new Response('OK', {
          status: 200,
          headers: {
            'Content-Type': 'text/plain; charset=utf-8',
            'Cache-Control': 'no-store',
          },
        }),

      // Legacy console URLs (pre-2.0 served the console under /console)
      '/console': redirectLegacyConsolePath,
      '/console/*': redirectLegacyConsolePath,

      // MCP / agent discovery (SEP-1649 Server Card + ARD manifest). Excluded from
      // static registration so we can attach CORS + server-side pageviews.
      [APPWRITE_MCP_SERVER_CARD_PATH]: async (req: Request) =>
        discoveryExportResponse(
          req,
          await readClientExportOrFallback(
            '.well-known/mcp/server-card.json',
            () => serializeDiscoveryJson(buildMcpServerCard()),
          ),
          MCP_SERVER_CARD_CONTENT_TYPE,
        ),
      [APPWRITE_MCP_DOCS_SERVER_CARD_PATH]: async (req: Request) =>
        discoveryExportResponse(
          req,
          await readClientExportOrFallback(
            '.well-known/mcp/docs/server-card.json',
            () => serializeDiscoveryJson(buildMcpDocsServerCard()),
          ),
          MCP_SERVER_CARD_CONTENT_TYPE,
        ),
      [APPWRITE_ARD_PATH]: async (req: Request) =>
        discoveryExportResponse(
          req,
          await readClientExportOrFallback(
            '.well-known/ard.json',
            () => serializeDiscoveryJson(buildArdDocument()),
          ),
          ARD_CONTENT_TYPE,
        ),
      [APPWRITE_AI_CATALOG_PATH]: async (req: Request) =>
        discoveryExportResponse(
          req,
          await readClientExportOrFallback(
            '.well-known/ai-catalog.json',
            () => serializeDiscoveryJson(buildAiCatalogDocument()),
          ),
          ARD_CONTENT_TYPE,
        ),
      [APPWRITE_AGENT_SKILLS_DISCOVERY_PATH]: async (req: Request) =>
        discoveryExportResponse(
          req,
          await readClientExportOrFallback(
            '.well-known/agent-skills/index.json',
            () => serializeDiscoveryJson(buildAgentSkillsDiscoveryDocument()),
          ),
          'application/json; charset=utf-8',
        ),

      // W3C change-password well-known URL (password managers).
      [CHANGE_PASSWORD_WELL_KNOWN_PATH]: (req: Request) =>
        wellKnownChangePasswordResponse(req) ??
        new Response('Not Found', { status: 404 }),
      [HTTP_STATUS_RELIABILITY_WELL_KNOWN_PATH]: (req: Request) =>
        wellKnownChangePasswordResponse(req) ??
        new Response('Not Found', { status: 404 }),
      [SECURITY_TXT_WELL_KNOWN_PATH]: (req: Request) =>
        wellKnownSecurityTxtResponse(req) ??
        new Response('Not Found', { status: 404 }),
      [APPLE_APP_SITE_ASSOCIATION_WELL_KNOWN_PATH]: (req: Request) =>
        wellKnownAppleAppSiteAssociationResponse(req) ??
        new Response('Not Found', { status: 404 }),

      // Serve static assets (preloaded or on-demand). robots.txt, sitemap.xml,
      // llms exports, and discovery documents are excluded so they use tracked
      // handlers above or fall through to TanStack.
      ...staticRoutes,

      // Fallback to TanStack Start handler for all other routes. HTML responses
      // get the runtime config stamped in (the SSR shell emits a placeholder).
      '/*': handleSsrRequest,
    },

    // Global error handler
    error(error) {
      log.error(
        `Uncaught server error: ${error instanceof Error ? error.message : String(error)}`,
      )
      captureServerException(error, { source: 'bun-serve-error' })
      return internalServerErrorResponse()
    },
  })

  log.success(`Server listening on http://localhost:${String(server.port)}`)
}

// Initialize the server
initializeServer().catch(async (error: unknown) => {
  log.error(`Failed to start server: ${String(error)}`)
  captureServerException(error, { source: 'server-initialize' })
  await flushSentryServer()
  process.exit(1)
})

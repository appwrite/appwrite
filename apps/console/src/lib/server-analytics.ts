/**
 * Server-side Plausible and Appwrite Analytics pageview tracking for non-HTML
 * endpoints (markdown exports, llms.txt, robots.txt, discovery JSON) that are
 * fetched by LLMs, crawlers, and scripts which never execute the client
 * analytics script.
 *
 * Events are sent to the upstream Plausible /api/event endpoint, and to the
 * Appwrite Analytics events endpoint on Cloud, with the visitor IP and user
 * agent forwarded. Appwrite Analytics needs APPWRITE_ANALYTICS_KEY for that: a
 * server-only secret, so it must stay out of the runtime config.
 * These are all public pages, so the full concrete path of the requested
 * page is reported (e.g. /blog/post/my-post.md), matching client-side
 * tracking for public pages.
 *
 * Loaded raw by Bun from `server.ts` (not Vite-bundled). Must stay free of
 * Vite-only constructs (`import.meta.env`, `?url` imports, path aliases).
 */
import {
  classifyAgentUserAgent,
  classifyAiReferrer,
} from './agent-user-agent.ts'
import { getAnalyticsArea, getAnalyticsSurface } from './analytics-route.ts'
import { getClientIpFromRequest } from './client-ip.ts'
import {
  isSelfHostedConsoleProfile,
  readRuntimeConfigFromEnv,
} from './runtime-config-shared.ts'

const PLAUSIBLE_ORIGIN_FALLBACK = 'https://plausible.io'

function resolvePlausibleEventUrl(scriptSrc: string): string {
  try {
    return new URL('/api/event', new URL(scriptSrc).origin).toString()
  } catch {
    return `${PLAUSIBLE_ORIGIN_FALLBACK}/api/event`
  }
}

export type ServerPageviewFormat = 'markdown' | 'text' | 'json'

function inferServerPageviewFormat(pathname: string): ServerPageviewFormat {
  if (pathname.endsWith('.json')) return 'json'
  if (pathname.endsWith('.md')) return 'markdown'
  // llms.txt / llms-full.txt / docs/llms.txt are Markdown indexes/dumps.
  if (pathname.includes('llms')) return 'markdown'
  if (
    pathname.endsWith('.txt') ||
    pathname.endsWith('.sh') ||
    pathname.endsWith('.ps1') ||
    pathname === '/robots.txt' ||
    pathname.endsWith('/robots.txt')
  ) {
    return 'text'
  }
  return 'markdown'
}

type TrackServerPageviewOptions = {
  /** Override inferred content format for the event props. */
  format?: ServerPageviewFormat
}

/** Fire-and-forget: analytics must never delay or break the response. */
export function trackServerPageview(
  request: Request,
  options: TrackServerPageviewOptions = {},
): void {
  if (process.env.TSS_PRERENDERING === 'true') return

  const config = readRuntimeConfigFromEnv(process.env)
  const scriptSrc = config.plausibleScriptSrc
  const analyticsKey = process.env.APPWRITE_ANALYTICS_KEY?.trim()
  const sendToAppwrite =
    !isSelfHostedConsoleProfile(config.consoleProfile) &&
    config.appwriteAnalyticsEndpoint &&
    config.appwriteAnalyticsProjectId &&
    config.appwriteAnalyticsPropertyId &&
    analyticsKey
  if (!scriptSrc && !sendToAppwrite) return

  try {
    const clientIp = getClientIpFromRequest(request)
    // Skip when we cannot forward a real visitor IP. Otherwise Plausible would
    // geo-locate our app server (Germany) and inflate country stats.
    if (!clientIp) return

    const url = new URL(request.url)
    const origin = url.origin
    const pathname = url.pathname || '/'
    const format = options.format ?? inferServerPageviewFormat(pathname)
    const userAgent = request.headers.get('user-agent') || 'Unknown'
    const referrer = request.headers.get('referer') || null
    const classified = classifyAgentUserAgent(userAgent)
    const aiReferrer = classifyAiReferrer(referrer)

    const pageUrl = `${origin}${pathname}`
    const props = {
      route: pathname,
      area: getAnalyticsArea(pathname),
      surface: getAnalyticsSurface(pathname),
      format,
      agent: classified.agent,
      bot: classified.kind,
      aiReferrer,
    }

    if (scriptSrc) {
      void fetch(resolvePlausibleEventUrl(scriptSrc), {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'User-Agent': userAgent,
          'X-Forwarded-For': clientIp,
        },
        body: JSON.stringify({
          name: 'pageview',
          url: pageUrl,
          domain: url.hostname,
          referrer,
          props,
        }),
      }).catch(() => {})
    }

    if (sendToAppwrite) {
      void fetch(
        `${config.appwriteAnalyticsEndpoint}/analytics/properties/${config.appwriteAnalyticsPropertyId}/events`,
        {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'X-Appwrite-Project': config.appwriteAnalyticsProjectId,
            'X-Appwrite-Key': analyticsKey,
          },
          // The API rejects the whole event when a value is over its limit
          body: JSON.stringify({
            name: 'pageview',
            url: pageUrl,
            referrer: referrer?.split(/[?#]/)[0].slice(0, 2048),
            props: Object.entries(props)
              .flat()
              .map((value) => value.slice(0, 255)),
            ip: clientIp,
            userAgent: userAgent.slice(0, 2048),
          }),
        },
      ).catch(() => {})
    }
  } catch {
    // Never block or fail the export response on analytics errors.
  }
}

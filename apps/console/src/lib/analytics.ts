import {
  getAnalyticsArea,
  getAnalyticsSurface,
  type AnalyticsSurface,
} from '@/lib/analytics-route'
import {
  trackAppwriteEvent,
  trackAppwritePageview,
} from '@/lib/appwrite-analytics'
import { getAttributionSearchForPlausible } from '@/lib/marketing/utm'
import { getActiveLanguage, type SupportedLanguage } from '@/lib/i18n/active-language'
import { getRuntimeConfig } from '@/lib/runtime-config'
import {
  getPlanNameFromTier,
  type CanonicalPlanId,
} from '@/lib/utils/plan-filter'

export {
  getAnalyticsArea,
  getAnalyticsSurface,
  type AnalyticsSurface,
} from '@/lib/analytics-route'

const PLAUSIBLE_EVENT_PATH = '/api/event'
const PLAUSIBLE_ORIGIN_FALLBACK = 'https://plausible.io'

/** Plausible script URL from runtime config (read at call time, not import). */
export function getPlausibleScriptSrc() {
  return getRuntimeConfig().plausibleScriptSrc
}

export function getPlausibleEventUrl(scriptSrc = getPlausibleScriptSrc()) {
  try {
    return new URL(PLAUSIBLE_EVENT_PATH, new URL(scriptSrc).origin).toString()
  } catch {
    return `${PLAUSIBLE_ORIGIN_FALLBACK}${PLAUSIBLE_EVENT_PATH}`
  }
}

export const ANALYTICS_ENABLED = Boolean(getPlausibleScriptSrc())

function isAnalyticsAllowed() {
  // Plausible is cookieless. Do not gate it on the cookie banner.
  return Boolean(getPlausibleScriptSrc())
}

export function getPlausibleInitScript() {
  const endpoint = JSON.stringify(getPlausibleEventUrl())
  const logging = import.meta.env.DEV ? 'true' : 'false'

  return `window.plausible=window.plausible||function(){(plausible.q=plausible.q||[]).push(arguments)},plausible.init=plausible.init||function(i){plausible.o=i||{}};
plausible.init({autoCapturePageviews:false,endpoint:${endpoint},captureOnLocalhost:/^(localhost|127(?:\\.\\d+){0,2}\\.\\d+|\\[::1\\])$/.test(location.hostname),logging:${logging}})`
}

export type AnalyticsEventName =
  | 'Beep Header Promo Shown'
  | 'Button Clicked'
  | 'Command Executed'
  | 'Control Changed'
  | 'Dialog Closed'
  | 'Dialog Opened'
  | 'Error Shown'
  | 'Experiment Exposed'
  | 'External Link Opened'
  | 'Filter Applied'
  | 'Form Submitted'
  | 'Form Validation Failed'
  | 'Menu Item Clicked'
  | 'Navigation Clicked'
  | 'Overview Quick Start Clicked'
  | 'Overview Resource Create Clicked'
  | 'Overview Resource Opened'
  | 'Overview Resource View All Clicked'
  | 'Pagination Changed'
  | 'Project Activated'
  | 'Project Activation Bar Shown'
  | 'Project Activation MCP Connected'
  | 'Project Activation Prompt Copy Failed'
  | 'Resource Created'
  | 'Resource Creation Failed'
  | 'Resource Deleted'
  | 'Search Performed'
  | 'Sort Changed'
  | 'Tab Changed'
  | 'Terraform Config Copied'
  | 'Terraform Promo Shown'
  | 'View Mode Changed'
  | 'Wizard Opened'
  | 'Wizard Option Selected'
  | 'WebMCP Tool Called'

export type AnalyticsPropValue = string | number | boolean | null | undefined
export type AnalyticsProps = Record<string, AnalyticsPropValue>

/** Login state for Plausible custom properties. */
export type AnalyticsAuth = 'user' | 'guest'

/**
 * Billing plan bucket for Plausible custom properties.
 * Uses canonical console plan ids; guests (and unknown org) use `none`.
 */
export type AnalyticsPlan = CanonicalPlanId | 'none'

export type AnalyticsSessionProps = {
  auth: AnalyticsAuth
  plan: AnalyticsPlan
  lang: SupportedLanguage
}

type PlausibleOptions = {
  url?: string
  u?: string
  props?: Record<string, string | number | boolean>
}

declare global {
  interface Window {
    plausible?: (
      eventName: 'pageview' | string,
      options?: PlausibleOptions,
    ) => void
  }
}

const DEFAULT_SESSION_PROPS: AnalyticsSessionProps = {
  auth: 'guest',
  plan: 'none',
  lang: 'en',
}

let sessionProps: AnalyticsSessionProps = { ...DEFAULT_SESSION_PROPS }

/**
 * Context of the open page, added to every event it sends, clicks included
 * (the upgrade page's entry source, mode and experiment variant). An event's
 * own props win over these.
 */
let pageProps: AnalyticsProps = {}

/** Set while a page is open; pass `null` when it closes. */
export function setAnalyticsPageProps(next: AnalyticsProps | null) {
  pageProps = next ?? {}
}

const RECENT_ACTION_KEY = 'analytics:recentAction'

/** A click on a control without a catalog action. */
export const UNTAGGED_ACTION = 'untagged'
/** Back or forward in the browser's history. */
export const HISTORY_ACTION = 'history'

export type RecentAnalyticsAction = { action: string; at: number }

/**
 * Remember the last thing that could have opened a page, so the page can say
 * what opened it: the catalog id of a tagged control, `untagged` for any other
 * control, or `history` for back and forward. The newest wins, so an older
 * tagged click never takes credit for a later one. Kept in sessionStorage to
 * survive a full page load.
 */
export function rememberAnalyticsAction(action: string, at = Date.now()) {
  if (typeof window === 'undefined') return
  try {
    window.sessionStorage.setItem(
      RECENT_ACTION_KEY,
      JSON.stringify({ action, at } satisfies RecentAnalyticsAction),
    )
  } catch {
    // Storage can be full or blocked; the source then reads as untagged.
  }
}

const rememberHistoryStep = () => rememberAnalyticsAction(HISTORY_ACTION)

/**
 * Back and forward open pages without a click. The router can render the page
 * it goes to within the same event, and listeners on `window` run in the order
 * they were added, so call this before the router is created.
 */
export function rememberHistorySteps() {
  if (typeof window === 'undefined') return
  window.addEventListener('popstate', rememberHistoryStep)
}

export function getRecentAnalyticsAction(): RecentAnalyticsAction | null {
  if (typeof window === 'undefined') return null
  try {
    const raw = window.sessionStorage.getItem(RECENT_ACTION_KEY)
    if (!raw) return null
    const value = JSON.parse(raw) as Partial<RecentAnalyticsAction>
    return typeof value.action === 'string' && typeof value.at === 'number'
      ? { action: value.action, at: value.at }
      : null
  } catch {
    return null
  }
}

/** The page open now and the one before it, as route templates. */
let routes: { current: string | null; previous: string | null } = {
  current: null,
  previous: null,
}

/** Record a page change. Nothing is sent: consent doesn't apply. */
export function noteAnalyticsRoute(route: string) {
  if (routes.current === route) return
  routes = { current: route, previous: routes.current }
}

/**
 * The page the user was on before `route`, as a route template, so a page
 * can say where its visit came from; `none` when `route` was the first page
 * of this document. Correct before and after `route` itself is recorded.
 */
export function getAnalyticsReferrerRoute(route: string) {
  const from = routes.current === route ? routes.previous : routes.current
  return from ?? 'none'
}

/**
 * Custom events must not create Plausible visits before the first pageview.
 * Waiting on auth/plan for pageviews while clicks/dialogs fire immediately
 * produced visitors with 0 pageviews (views/visit < 1, ~1s duration).
 */
let hasTrackedPageview = false
type PendingAnalyticsEvent = {
  eventName: string
  options?: PlausibleOptions
}
const pendingAnalyticsEvents: PendingAnalyticsEvent[] = []

/**
 * Sync auth/plan/lang from React (account + active org plan + i18n).
 * Call during render so pageviews/events in the same commit see fresh values.
 */
export function setAnalyticsSessionProps(
  next: Partial<AnalyticsSessionProps>,
) {
  sessionProps = {
    ...sessionProps,
    ...next,
  }
}

export function getAnalyticsSessionProps(): AnalyticsSessionProps {
  return {
    ...sessionProps,
    // Prefer live language in case it changed outside the sync component.
    lang: getActiveLanguage(),
  }
}

export function getAnalyticsPlanFromBillingId(
  planId: string | null | undefined,
): AnalyticsPlan {
  if (!planId) return 'none'
  return getPlanNameFromTier(planId)
}

function normalizeAnalyticsProps(props: AnalyticsProps = {}) {
  return Object.fromEntries(
    Object.entries(props).filter(
      ([, value]) => value !== null && value !== undefined,
    ),
  ) as Record<string, string | number | boolean>
}

/**
 * The route template on every surface (`/blog/$slug`,
 * `/projects/$projectId`), never a concrete path with IDs or slugs in it.
 */
export function getAnalyticsRouteTemplate(
  routeId: string | undefined,
  pathname: string,
) {
  const template = routeId
    ?.split('/')
    .filter(Boolean)
    .filter((part) => !part.startsWith('_'))
    .join('/')

  return template ? `/${template}` : pathname || '/'
}

/**
 * Route path used for analytics. Public pages (marketing, docs, blog, ...)
 * report the full concrete pathname so per-page traffic is visible.
 * Console, account, and auth routes report the sanitized route template
 * (e.g. /projects/$projectId/databases/$databaseId) so raw IDs never leave.
 */
export function getAnalyticsRoutePath(
  routeId: string | undefined,
  pathname: string,
) {
  const routePath = getAnalyticsRouteTemplate(routeId, pathname)
  const surface = getAnalyticsSurface(routePath)
  if (surface === 'marketing' || surface === 'docs') {
    return pathname || routePath
  }

  return routePath
}

export function getAnalyticsRouteUrl(routePath: string) {
  if (typeof window === 'undefined') return routePath
  return `${window.location.origin}${routePath}`
}

function surfaceIncludesAttributionQuery(surface: AnalyticsSurface): boolean {
  return surface === 'marketing' || surface === 'docs'
}

/** Plausible pageview URL; includes attribution query on marketing/docs only. */
export function getAnalyticsPageviewUrl(routePath: string) {
  if (typeof window === 'undefined') return routePath

  const surface = getAnalyticsSurface(routePath)
  const attributionSearch = surfaceIncludesAttributionQuery(surface)
    ? getAttributionSearchForPlausible(window.location.search)
    : ''

  return `${window.location.origin}${routePath}${attributionSearch}`
}

function getGlobalAnalyticsProps(routePath?: string): AnalyticsProps {
  const session = getAnalyticsSessionProps()
  return {
    auth: session.auth,
    plan: session.plan,
    lang: session.lang,
    ...(routePath ? { surface: getAnalyticsSurface(routePath) } : {}),
  }
}

function flushPendingAnalyticsEvents() {
  if (typeof window === 'undefined' || !window.plausible) return
  while (pendingAnalyticsEvents.length > 0) {
    const pending = pendingAnalyticsEvents.shift()
    if (!pending) break
    window.plausible(pending.eventName, pending.options)
  }
}

const MAX_PENDING_ANALYTICS_EVENTS = 20

let pendingPageviewPath: string | null = null

function getPageviewOptions(routePath: string): PlausibleOptions {
  return {
    url: getAnalyticsPageviewUrl(routePath),
    props: normalizeAnalyticsProps({
      route: routePath,
      area: getAnalyticsArea(routePath),
      ...getGlobalAnalyticsProps(routePath),
    }),
  }
}

function sendPageView(routePath: string) {
  if (!window.plausible) return false

  window.plausible('pageview', getPageviewOptions(routePath))
  hasTrackedPageview = true
  flushPendingAnalyticsEvents()
  return true
}

/** Flush a pageview queued before the Plausible stub was injected. */
export function flushPendingPageView() {
  if (!pendingPageviewPath) return
  if (!isAnalyticsAllowed() || typeof window === 'undefined') return
  const routePath = pendingPageviewPath
  pendingPageviewPath = null
  sendPageView(routePath)
}

export function trackPageView(routePath: string) {
  if (typeof window === 'undefined') return
  // Appwrite Analytics runs whether or not Plausible is configured
  trackAppwritePageview(getPageviewOptions(routePath))
  if (!isAnalyticsAllowed()) return
  // Plausible's init stub queues until the remote script loads. If the stub is
  // not in the page yet, keep the latest path and send it when the stub lands.
  if (!window.plausible) {
    pendingPageviewPath = routePath
    return
  }

  pendingPageviewPath = null
  sendPageView(routePath)
}

export function trackEvent(
  eventName: AnalyticsEventName | string,
  props: AnalyticsProps = {},
  options: { routePath?: string; url?: string } = {},
) {
  if (typeof window === 'undefined') return

  const routePath = options.routePath
  const plausibleOptions: PlausibleOptions = {
    url:
      options.url ?? (routePath ? getAnalyticsRouteUrl(routePath) : undefined),
    props: normalizeAnalyticsProps({
      ...(routePath
        ? { route: routePath, area: getAnalyticsArea(routePath) }
        : {}),
      ...pageProps,
      ...props,
      // Session dimensions win so callers cannot accidentally override them.
      ...getGlobalAnalyticsProps(routePath),
    }),
  }

  // Appwrite Analytics doesn't need a pageview first, so it skips the queue.
  trackAppwriteEvent(eventName, plausibleOptions)
  if (!isAnalyticsAllowed()) return

  if (!hasTrackedPageview) {
    if (pendingAnalyticsEvents.length < MAX_PENDING_ANALYTICS_EVENTS) {
      pendingAnalyticsEvents.push({ eventName, options: plausibleOptions })
    }
    return
  }

  window.plausible?.(eventName, plausibleOptions)
}

export function getSafeInternalPathParts(pathname: string) {
  const parts = pathname.split('/').filter(Boolean)
  if (parts[0] === 'projects') {
    return { scope: 'project', area: parts[2] ?? 'overview' }
  }
  if (parts[0] === 'organizations') {
    return { scope: 'organization', area: parts[2] ?? 'overview' }
  }
  return { scope: parts[0] ?? 'root', area: parts[0] ?? 'root' }
}

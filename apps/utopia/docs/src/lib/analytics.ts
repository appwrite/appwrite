import { Analytics, Client, Tracking } from 'appwrite'

const ENDPOINT = 'https://fra.cloud.appwrite.io/v1'
const PROJECT_ID = 'utopia'
const TRACKING_ID = 'utopia-rs'
// The property accepts events from these origins only, so a local server or a branch preview sends nothing.
const HOSTS = ['utopia-rs.dev', 'utopia-docs.appwrite.network']

let client: Client | undefined
let tracking: Tracking | undefined

/** Shared Appwrite client for browser-side analytics. */
export function getAppwriteClient() {
  if (typeof window === 'undefined') {
    throw new Error('Appwrite client is only available in the browser')
  }
  if (!client) {
    client = new Client().setEndpoint(ENDPOINT).setProject(PROJECT_ID)
  }
  return client
}

/** Start automatic analytics once per session (respects Do Not Track by default). */
export function initAnalyticsTracking() {
  if (typeof window === 'undefined' || tracking) return tracking
  if (!HOSTS.includes(location.hostname)) return undefined
  tracking = new Tracking(new Analytics(getAppwriteClient()), TRACKING_ID)
  // Every event the SDK sends (pageviews, scroll, engagement, outbound, downloads) reports
  // `currentPageUrl()`, which is `location.href`. Report the page without its query and fragment,
  // so what a visitor types in a search (`?q=`) never leaves the browser.
  ;(tracking as unknown as { currentPageUrl: () => string }).currentPageUrl = () => location.origin + location.pathname
  tracking.start()
  tracking.enableAutoDownloadTracking()
  return tracking
}

export function getAnalyticsTracking() {
  if (typeof window === 'undefined') return undefined
  return tracking ?? initAnalyticsTracking()
}

type EventProps = Record<string, string | number | boolean>

export function trackDocsEvent(name: string, props?: EventProps) {
  getAnalyticsTracking()?.track(name, props ? { props } : undefined)
}

export function trackDocsPageview() {
  getAnalyticsTracking()?.pageview()
}

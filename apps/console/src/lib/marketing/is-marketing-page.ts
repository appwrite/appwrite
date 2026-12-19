export {
  MARKETING_PAGE_PATHS,
  normalizeMarketingPath,
} from '@/lib/marketing/marketing-page-paths'
import { isMarketingPagePath } from '@/lib/marketing/is-marketing-page-path'
import { isMarketingRouteMatch } from '@/lib/marketing/route-static-data'
import { isRootHomeMatch, ROOT_HOME_ROUTE_ID } from '@/lib/root-guest-redirect'

export { isMarketingPagePath } from '@/lib/marketing/is-marketing-page-path'
export {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  isMarketingRouteMatch,
} from '@/lib/marketing/route-static-data'

type MarketingRouteMatch = {
  routeId?: string
  status?: string
  loaderData?: unknown
  staticData?: unknown
}

type MarketingRouteInput = {
  pathname?: string
  matches?: Array<MarketingRouteMatch>
}

/**
 * Central runtime marketing-page check.
 *
 * Prefer route staticData when matches are available, and fall back to pathname
 * rules for code that runs outside router context (redirects, 404s, panes, etc.).
 *
 * The root route (`/_marketing/`) is a blank console redirect hop for signed-in
 * users and while pending; it only counts as a marketing page once its loader
 * resolves to `{ view: 'home' }`.
 */
export function isMarketingPage({
  pathname,
  matches,
}: MarketingRouteInput): boolean {
  return (
    matches?.some((match) =>
      match.routeId === ROOT_HOME_ROUTE_ID
        ? isRootHomeMatch([match])
        : isMarketingRouteMatch(match),
    ) || (pathname ? isMarketingPagePath(pathname) : false)
  )
}

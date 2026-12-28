import { createFileRoute, redirect } from '@tanstack/react-router'
import { HOME_HERO_TEST, HOME_PRODUCTS_TEST } from '@/lib/ab-tests'
import { resolveVisitorVariant } from '@/lib/ab-test-visitor'
import { getHomePageHead } from '@/components/pages/home/head'
import { preloadInitOrgPromoBanner } from '@/lib/marketing/MarketingSiteLayout'
import { View as HomeView } from '@/components/pages/home/View'
import {
  resolveRootHopPathname,
  type RootHomeLoaderData,
} from '@/lib/root-guest-redirect'
import {
  hasRootSessionCookie,
  shouldServerRenderRootHome,
} from '@/lib/root-home-ssr'
import { MARKETING_PAGE_ROUTE_STATIC_DATA } from '@/lib/marketing/route-static-data'
import {
  consoleAccountQueryOptions,
  isConsoleAccountQuerySettled,
} from '@/lib/react-query/hooks/console-account'

/**
 * The marketing homepage, server-rendered for everyone. A signed-in visitor
 * sees it too and enters the Console at `CONSOLE_ENTRY_PATH`: redirecting them
 * from here made `/` an empty, client-rendered document for every request that
 * carried a session cookie, valid or expired. With marketing off (self-hosted)
 * or pre-launch on there is no homepage, and the client loader moves on (see
 * `resolveRootHopPathname`).
 */
export const Route = createFileRoute('/_marketing/')({
  staticData: {
    ...MARKETING_PAGE_ROUTE_STATIC_DATA,
    headerBanner: 'init-org-promo',
  },
  ssr: () => shouldServerRenderRootHome(),
  head: getHomePageHead,
  loader: async ({ context, location }): Promise<RootHomeLoaderData> => {
    if (typeof window !== 'undefined') {
      const hop = resolveRootHopPathname()
      if (hop === '/init') {
        throw redirect({
          href: `${hop}${window.location.search}`,
          replace: true,
          reloadDocument: true,
        })
      }
      if (hop) {
        throw redirect({ to: hop, search: location.search, replace: true })
      }
    }

    // The Init banner above the header must be ready before the page paints.
    await preloadInitOrgPromoBanner().catch(() => undefined)

    // The homepage tests are for guests, as they were while `/` sent everyone else to
    // the Console. The session cookie is HttpOnly: the server reads it from the
    // request, and the client goes by the account once it has been looked up.
    const guest =
      typeof window === 'undefined'
        ? !hasRootSessionCookie()
        : isConsoleAccountQuerySettled(context.queryClient) &&
          !context.queryClient.getQueryData(
            consoleAccountQueryOptions().queryKey,
          )
    return {
      view: 'home',
      hero: guest ? resolveVisitorVariant(HOME_HERO_TEST) : undefined,
      products: guest ? resolveVisitorVariant(HOME_PRODUCTS_TEST) : undefined,
    }
  },
  component: RootPage,
})

function RootPage() {
  const { hero, products } = Route.useLoaderData()
  return <HomeView hero={hero} products={products} />
}

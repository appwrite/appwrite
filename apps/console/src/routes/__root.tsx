import { installBrowserApi } from '@/lib/browser-api'
import interRegularUrl from '../assets/fonts/inter/inter-v8-latin-regular.woff2?url'
import interSemiboldUrl from '../assets/fonts/inter/inter-v8-latin-600.woff2?url'
import aeonikRegularUrl from '../assets/fonts/aeonik-pro/AeonikPro-Regular.woff2?url'
import interLatinRegularUrl from '../assets/fonts/inter/inter-latin-400-normal.woff2?url'
import debugThemesCssUrl from '@/styles/debug-themes.css?url'
import {
  HeadContent,
  Scripts,
  ScriptOnce,
  createRootRouteWithContext,
  redirect,
} from '@tanstack/react-router'
import { getRuntimeConfig, getRuntimeConfigScript } from '@/lib/runtime-config'
import { getSsrClientIpScript } from '@/lib/ssr-client-ip'
import { getSsrVisitorCountryScript } from '@/lib/ssr-visitor-country'
import { getLocalePrefetchScript } from '@/lib/locale/prefetch-locale'

import type { QueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { useQueryClient } from '@tanstack/react-query'
import {
  lazy,
  Suspense,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import { ThemeProvider, useTheme } from 'next-themes'
import {
  applyFaviconHref,
  applyFaviconVariant,
  getDefaultFaviconVariant,
} from '@/lib/favicon'
import { isLegacyTheme, LEGACY_ICON_SRC } from '@/lib/legacy-theme-assets'
import { AgentChatStateProvider } from '@/components/global/providers/AgentChatContext'
import { DocsPreviewProvider } from '@/components/global/providers/DocsPreviewProvider'
import { DocsContentHmrRefresh } from '@/lib/docs/DocsContentHmrRefresh'
import '@/lib/docs/docs-content-hmr-runtime'
import { ConsoleRightPaneProvider } from '@/components/global/providers/ConsoleRightPaneContext'
import { DebugDemoNavigatorMount } from '@/components/global/providers/DebugDemoNavigatorMount'
import { DebugMenuMount } from '@/components/global/providers/DebugMenuMount'
import { PromoBannerProvider } from '@/components/global/providers/PromoBanner'
import { CookieConsentProvider } from '@/components/global/providers/CookieConsent'
import { DebugModeProvider } from '@/components/global/providers/DebugMode'
import { ScreenshotModeProvider } from '@/components/global/providers/ScreenshotMode'
import { AnalyticsSessionPropsSync } from '@/components/global/providers/AnalyticsSessionPropsSync'
import { RootShellCatchBoundary } from '@/components/global/providers/RootShellCatchBoundary'
import { OptionalCatchBoundary } from '@/components/global/providers/OptionalCatchBoundary'
import { NavigationHistoryProvider } from '@/components/global/providers/NavigationHistoryProvider'
import { ErrorComponent } from '@/components/error/Component'
import { RecentResourcesProvider } from '@/components/global/providers/RecentResourcesProvider'
import {
  FULLSCREEN_LOADER_HIDE_MS,
  FullscreenLoader,
} from '@/components/ui/loader'
import {
  isInitialLoaderSkippedRoute,
  shouldShowInitialLoaderForPath,
  useInitialLoader,
} from '@/hooks/use-initial-loader'
import { hasInitialLoaderCompleted } from '@/lib/initial-loader/shell-gates'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { isConsoleImpersonationActive } from '@/lib/console-impersonation'
import {
  linkSignUpSources,
  saveReferrerAndUtmSource,
} from '@/lib/marketing/utm'
import { recordVisitorAbTests } from '@/lib/ab-test-visitor'
import { PreLaunchRedirect } from '@/components/global/auth/PreLaunchRedirect'
import { MarketingDisabledRedirect } from '@/components/global/auth/MarketingDisabledRedirect'
import { SelfHostedRouteRedirect } from '@/components/global/auth/SelfHostedRouteRedirect'
import { MARKETING_DISABLED_BOOT_SCRIPT } from '@/lib/marketing/marketing-route-guard'
import {
  isPreLaunchAllowedPath,
  isPreLaunchModeEnabled,
  PRE_LAUNCH_BOOT_SCRIPT,
} from '@/lib/pre-launch'
import { STALE_CHUNK_BOOT_SCRIPT } from '@/lib/stale-chunk-error'
import { isEmbedPlayerPath } from '@/lib/videos/embed-player-path'
import { getStatusBannerParts } from '@/lib/cloud-status-copy'
import { useDebugOverrides } from '@/lib/debug-overrides'
import {
  applyScreenshotModeOrganizationName,
  isScreenshotModeActive,
  readScreenshotModeOpen,
  subscribeScreenshotMode,
} from '@/lib/screenshot-mode'
import { PageDirectionProvider } from '@/lib/layout/page-direction'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { useAppwriteCloudStatus } from '@/lib/react-query/hooks/status'
import { DynamicFavicon } from '@/components/global/shared/DynamicFavicon'
import {
  useLocation,
  useMatches,
  useRouter,
  useRouterState,
} from '@tanstack/react-router'
import { useGlobalAnalyticsTracker } from '@/hooks/use-global-analytics-tracker'
import {
  getConsoleRouteIds,
  withPageTitleNameContext,
} from '@/lib/utils/page-title'
import { getRequestSiteOrigin } from '@/lib/marketing/site-origin'
import { HOST_SPLIT_REDIRECT_STATUS } from '@/lib/console-host-split'
import { resolveHostSplitRedirect } from '@/lib/console-host-redirect'
import { getSeoRobotsMetaTags, NOINDEX_ROBOTS_META } from '@/lib/seo/indexing'
import { isSearchNonIndexablePath } from '@/lib/seo/non-indexable-paths'
import { I18nProvider } from '@/lib/i18n'
import { getActiveProfileWithoutDebugOverride } from '@/lib/console-profiles'
import {
  MARKETING_DOCUMENT_SCROLL_CLASS,
  setMarketingDocumentScroll,
} from '@/lib/layout/marketing-document-scroll'
import { shouldUseMarketingDocumentScroll } from '@/lib/marketing/marketing-route-shell'
import { isMarketingPage } from '@/lib/marketing/is-marketing-page'
import { useIsMarketingPage } from '@/hooks/use-is-marketing-page'
import { MarketingSiteLayoutGate } from '@/lib/marketing/MarketingSiteLayoutGate'
import { DevConstructionStripe } from '@/components/global/layout/DevConstructionStripe'
import {
  isConsoleRedirectHopPath,
  isRootHomeMatch,
  ROOT_HOME_ROUTE_ID,
} from '@/lib/root-guest-redirect'
import { cn } from '@/lib/utils'

const ConsoleRightPaneLazy = lazy(() =>
  import('@/components/global/providers/ConsoleRightPane').then((m) => ({
    default: m.ConsoleRightPane,
  })),
)

const ConsoleRootMountsLazy = lazy(() =>
  import('@/components/global/providers/ConsoleRootMounts').then((m) => ({
    default: m.ConsoleRootMounts,
  })),
)

const ToasterLazy = lazy(() =>
  import('@/components/ui/sonner').then((m) => ({
    default: m.Toaster,
  })),
)

interface MyRouterContext {
  queryClient: QueryClient
}

/**
 * Inline script that runs before first paint (via ScriptOnce). Applies theme
 * class to <html> so the initial loader respects user choice first, then
 * defaults to dark. Must match next-themes storageKey ("theme") and logic.
 */
const THEME_SCRIPT = `(function(){
  try {
    var t = localStorage.getItem('theme') || 'dark';
    if (t === 'classic' || t === 'system') { localStorage.setItem('theme', 'dark'); t = 'dark'; }
    var r = t;
    var e = document.documentElement;
    ['light','dark','system','crazy','stealth','classic','premium','high-contrast','barbie','nineties','legacy'].forEach(function(c){e.classList.remove(c);});
    e.classList.add(r);
    try {
      var langPref = localStorage.getItem('debug:language');
      var resolvedLang = 'en';
      var dir = 'ltr';
      if (langPref === 'he') {
        resolvedLang = 'he';
        dir = 'rtl';
      } else if (langPref === 'ja') {
        resolvedLang = 'ja';
      } else if (langPref === 'pt-br') {
        resolvedLang = 'pt-br';
      } else {
        var pd = localStorage.getItem('debug:pageDirection');
        if (pd === 'rtl') dir = 'rtl';
      }
      e.setAttribute('lang', resolvedLang);
      e.setAttribute('dir', dir);
    } catch (e3) {}
    if (location.pathname === '/player' || location.pathname.indexOf('/player/') === 0) {
      e.classList.add('embed-player');
      e.style.background = '#000';
      e.style.colorScheme = 'dark';
      if (document.body) {
        document.body.style.background = '#000';
        document.body.style.colorScheme = 'dark';
      }
    }
  } catch (e) {}
})()`

const scripts: React.DetailedHTMLProps<
  React.ScriptHTMLAttributes<HTMLScriptElement>,
  HTMLScriptElement
>[] = []

/**
 * Font preloads aligned with VITE_CONSOLE_PROFILE. Cloud uses Aeonik (appwrite/website);
 * self-hosted uses Inter from appwrite/console static fonts. Debug menu profile override
 * is client-only, so preloads follow the build env until the user refreshes after switching.
 */
function getHeadFontPreloads() {
  const raw = getRuntimeConfig()
    .consoleProfile.toLowerCase()
    .trim()
    .replace(/\s+/g, '-')
  if (raw === 'self-hosted') {
    return [
      {
        rel: 'preload' as const,
        href: interRegularUrl,
        as: 'font' as const,
        type: 'font/woff2',
        crossOrigin: 'anonymous' as const,
      },
      {
        rel: 'preload' as const,
        href: interSemiboldUrl,
        as: 'font' as const,
        type: 'font/woff2',
        crossOrigin: 'anonymous' as const,
      },
    ]
  }
  return [
    {
      rel: 'preload' as const,
      href: aeonikRegularUrl,
      as: 'font' as const,
      type: 'font/woff2',
      crossOrigin: 'anonymous' as const,
    },
    {
      rel: 'preload' as const,
      href: interLatinRegularUrl,
      as: 'font' as const,
      type: 'font/woff2',
      crossOrigin: 'anonymous' as const,
    },
  ]
}

export const Route = createRootRouteWithContext<MyRouterContext>()({
  beforeLoad: ({ location, matches, preload }) => {
    // Console routes on the Console host and the website on the website host,
    // when they are split (src/lib/console-host-split.ts). Preloads only warm
    // the cache; the navigation itself redirects.
    if (!preload) {
      const hostSplitHref = resolveHostSplitRedirect({
        pathname: location.pathname,
        searchStr: location.searchStr,
        routeIds: matches.map((match) => match.routeId),
      })
      if (hostSplitHref) {
        throw redirect({
          href: hostSplitHref,
          statusCode: HOST_SPLIT_REDIRECT_STATUS,
        })
      }
    }
    if (typeof window === 'undefined') return
    if (!isPreLaunchModeEnabled()) return
    if (isPreLaunchAllowedPath(location.pathname)) return
    throw redirect({ to: '/init', replace: true })
  },
  loader: async () => {
    // Client-side authentication is handled by RequireAuth component
    // Return null for currentUser - it will be fetched client-side
    return {
      currentUser: null,
    }
  },
  // Explicit root error UI; reporting goes through router defaultOnCatch
  // (route onCatch typing omits errorInfo, so we do not override it here).
  errorComponent: ({ error, info, reset }) => (
    <ErrorComponent error={error} info={info} reset={reset} />
  ),
  head: ({ matches }) => {
    const pathname = matches.at(-1)?.pathname ?? '/'
    const robotsMeta = isSearchNonIndexablePath(pathname)
      ? [NOINDEX_ROBOTS_META]
      : getSeoRobotsMetaTags(getRequestSiteOrigin())
    const useMarketingCss =
      getActiveProfileWithoutDebugOverride().features.marketing &&
      !isEmbedPlayerPath(pathname) &&
      isMarketingPage({ pathname, matches })
    const baseUrl = import.meta.env.BASE_URL ?? '/'
    const assetOrigin =
      !import.meta.env.DEV &&
      (baseUrl.startsWith('http://') || baseUrl.startsWith('https://'))
        ? new URL(baseUrl).origin
        : null

    return {
      meta: [
        {
          name: 'viewport',
          content:
            'width=device-width, initial-scale=1, maximum-scale=5, viewport-fit=cover',
        },
        {
          title: 'Appwrite Console',
        },
        ...robotsMeta,
      ],
      links: [
        ...(assetOrigin
          ? [
              {
                rel: 'preconnect' as const,
                href: assetOrigin,
                crossOrigin: 'anonymous' as const,
              },
            ]
          : []),
        {
          rel: 'icon',
          href: import.meta.env.DEV ? '/logo-theme.svg' : '/favicon.svg',
          type: 'image/svg+xml',
        },
        ...(import.meta.env.DEV
          ? []
          : [
              {
                rel: 'icon' as const,
                href: '/favicon-96x96.png',
                type: 'image/png',
                sizes: '96x96',
              },
              {
                rel: 'icon' as const,
                href: '/favicon-48x48.png',
                type: 'image/png',
                sizes: '48x48',
              },
              {
                rel: 'shortcut icon' as const,
                href: '/favicon.ico',
              },
            ]),
        {
          rel: 'apple-touch-icon',
          href: '/apple-touch-icon.png',
          sizes: '180x180',
        },
        {
          rel: 'manifest',
          href: '/manifest.json',
        },
        ...getHeadFontPreloads(),
        // TanStack Start dev manifest omits CSS assets (styles load only after JS).
        // Production SSR/prerender emits each shell's CSS via layout route imports
        // (`routes/_marketing.tsx` + `docs.tsx` → marketing.css; Console layouts → console-app.css).
        ...(import.meta.env.DEV
          ? [
              {
                rel: 'stylesheet' as const,
                href: useMarketingCss
                  ? '/src/styles/marketing.css?direct'
                  : '/src/styles/console-app.css?direct',
                type: 'text/css',
              },
            ]
          : []),
      ],
      scripts: [...scripts],
    }
  },

  shellComponent: RootDocument,
})

/** Load debug-only theme stylesheets on demand when a hidden debug theme is active. */
function DebugThemeStylesLoader() {
  const { theme, resolvedTheme } = useTheme()
  useEffect(() => {
    const active = theme ?? resolvedTheme
    if (
      !active ||
      active === 'dark' ||
      active === 'light' ||
      active === 'system'
    ) {
      return
    }
    if (document.querySelector('link[data-debug-themes-css]')) return
    const link = document.createElement('link')
    link.rel = 'stylesheet'
    link.href = debugThemesCssUrl
    link.setAttribute('data-debug-themes-css', '')
    document.head.appendChild(link)
  }, [theme, resolvedTheme])
  return null
}

/** Remap removed themes so old localStorage values do not leave stale classes. */
function MigrateRemovedThemes() {
  const { theme, setTheme } = useTheme()
  useEffect(() => {
    if (theme === 'classic' || theme === 'system') setTheme('dark')
  }, [theme, setTheme])
  return null
}

/** Swap favicon to the classic Appwrite mark while the legacy debug theme is active. */
function LegacyThemeFavicon() {
  const { theme, resolvedTheme } = useTheme()
  const wasLegacyRef = useRef(false)

  useEffect(() => {
    if (isLegacyTheme(theme, resolvedTheme)) {
      wasLegacyRef.current = true
      applyFaviconHref(LEGACY_ICON_SRC, {
        cacheBust: false,
        source: 'legacy-theme',
        reason: 'Legacy debug theme is active',
        variant: 'default',
      })
      return
    }

    if (!wasLegacyRef.current) return
    wasLegacyRef.current = false

    const variant = getDefaultFaviconVariant()
    applyFaviconVariant(variant, {
      cacheBust: false,
      source: 'default',
      reason: 'Idle (default favicon)',
    })
  }, [theme, resolvedTheme])

  return null
}

/**
 * The theme provider, rendered on the server and on every client render so the
 * page under it keeps its server-rendered DOM. Adding it only after mount
 * changed the type of every page's ancestor, so React threw the hydrated page
 * away and built it again: every entrance animation played twice. The inline
 * theme script has already set the class before paint; consumers that draw by
 * theme wait for mount, as next-themes expects.
 */
const APP_THEMES = [
  'light',
  'dark',
  'crazy',
  'stealth',
  'premium',
  'high-contrast',
  'barbie',
  'nineties',
  'legacy',
]

function RootThemeProvider({ children }: { children: React.ReactNode }) {
  return (
    <ThemeProvider
      attribute="class"
      defaultTheme="dark"
      enableSystem={false}
      disableTransitionOnChange
      themes={APP_THEMES}
    >
      <MigrateRemovedThemes />
      <DebugThemeStylesLoader />
      <LegacyThemeFavicon />
      {children}
    </ThemeProvider>
  )
}

/**
 * Renders children only after client mount. Use for components that call
 * next-themes useTheme() so they never run during SSR (avoids useContext crash).
 */
function ClientOnly({ children }: { children: React.ReactNode }) {
  const [mounted, setMounted] = useState(false)
  useEffect(() => {
    setMounted(true)
  }, [])
  if (!mounted) return null
  return <>{children}</>
}

function ContextualDocumentTitle() {
  const location = useLocation()
  const queryClient = useQueryClient()
  const previousContextPart = useRef<string | undefined>(undefined)
  useMatches()

  useEffect(() => {
    if (typeof document === 'undefined') return

    const { projectId, orgId } = getConsoleRouteIds(location.pathname)
    const project = projectId
      ? (queryClient.getQueryData(['project', projectId]) as
          | { name?: string }
          | undefined)
      : undefined
    const organization = orgId
      ? ((queryClient.getQueryData(['organization', orgId]) as
          | { name?: string }
          | undefined) ??
        (
          queryClient.getQueryData(['organizations', 'console']) as
            | { teams?: { $id?: string; name?: string }[] }
            | undefined
        )?.teams?.find((team) => team.$id === orgId))
      : undefined
    const organizationName = organization?.name
      ? isScreenshotModeActive()
        ? applyScreenshotModeOrganizationName({ name: organization.name }).name
        : organization.name
      : undefined
    const contextPart = project?.name ?? organizationName

    const nextTitle = withPageTitleNameContext(document.title, {
      projectName: project?.name,
      organizationName,
      previousContextPart: previousContextPart.current,
    })
    if (document.title !== nextTitle) {
      document.title = nextTitle
    }
    previousContextPart.current = contextPart
  })

  return null
}

/** Full-viewport shell: construction stripe spans main column + right pane. */
function RootAppShell({ children }: { children: React.ReactNode }) {
  // Use the rendered location, not the pending one. During `/` -> org the
  // desired path can already be the destination while the outlet is still
  // the blank hop (and `resolvedLocation` is still undefined on initial load);
  // wrapping that hop would flash the marketing header and footer.
  const renderedPathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const rootHome = useRouterState({
    select: (s) => isRootHomeMatch(s.matches),
  })
  const unresolvedRootHop = useRouterState({
    select: (s) =>
      !isRootHomeMatch(s.matches) &&
      s.matches.some((m) => m.routeId === ROOT_HOME_ROUTE_ID),
  })
  const marketingRoute =
    rootHome || isMarketingPage({ pathname: renderedPathname })
  if (
    isEmbedPlayerPath(renderedPathname) ||
    unresolvedRootHop ||
    (isConsoleRedirectHopPath(renderedPathname) && !rootHome)
  ) {
    return <>{children}</>
  }

  return (
    <div className="root-container flex w-full min-w-0 flex-col overflow-hidden">
      <DevConstructionStripe />
      <div className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
        {/* min-w-0: marketing document-scroll mode forces `overflow: visible`
            here (styles.css), which revives the flex `min-width: auto` floor.
            Without it any over-wide descendant (promo banners, code blocks)
            stretches the whole shell past the viewport and the page pans
            sideways on mobile. */}
        <div className="root-scroll-container h-full min-h-0 min-w-0 flex-1 overflow-hidden">
          <MarketingSiteLayoutGate>{children}</MarketingSiteLayoutGate>
        </div>
        {!marketingRoute ? (
          <ClientOnly>
            <Suspense fallback={null}>
              <ConsoleRightPaneLazy />
            </Suspense>
          </ClientOnly>
        ) : null}
      </div>
    </div>
  )
}

const STATUS_PAGE_URL = 'https://appwrite.online'

function RootFullscreenLoaderController({
  shellRef,
}: {
  shellRef: React.RefObject<HTMLDivElement | null>
}) {
  const { isLoading, skipStaticLoader } = useInitialLoader()
  const pathname = useRouterState({
    select: (s) => s.location.pathname,
  })
  const embedPlayer = isEmbedPlayerPath(pathname)
  const [clientMounted, setClientMounted] = useState(false)
  const { isCloud, features } = useConsoleProfile()
  const { account, isFetched } = useAuth()
  const cloudStatusEnabled = isCloud && features.systemStatus
  const showCloudStatusToOperator =
    isFetched && isOperatorAccount(account as OperatorAccount)
  const { data: statusData, isSuccess: isStatusSuccess } =
    useAppwriteCloudStatus(cloudStatusEnabled && showCloudStatusToOperator)
  const { showFullscreenLoader } = useDebugOverrides()
  const [screenshotModeOpen, setScreenshotModeOpen] = useState(() =>
    readScreenshotModeOpen(),
  )

  const loaderVisible =
    !embedPlayer && (showFullscreenLoader || (!skipStaticLoader && isLoading))
  const shellRevealedRef = useRef(!loaderVisible)
  const isLoaderVisible = isLoading || showFullscreenLoader

  useEffect(() => {
    if (!isLoaderVisible) return
    setClientMounted(true)
  }, [isLoaderVisible])

  useEffect(() => subscribeScreenshotMode(setScreenshotModeOpen), [])

  useEffect(() => {
    const el = shellRef.current
    return () => {
      if (el && !shellRevealedRef.current) {
        el.classList.remove('pointer-events-none')
        el.style.opacity = '1'
      }
    }
  }, [shellRef])

  useEffect(() => {
    const el = shellRef.current
    if (loaderVisible) {
      shellRevealedRef.current = false
      if (el) {
        el.classList.add('pointer-events-none')
        el.style.opacity = '0'
      }
      return
    }

    if (shellRevealedRef.current) return

    const reduceMotion = window.matchMedia(
      '(prefers-reduced-motion: reduce)',
    ).matches
    if (reduceMotion || !el) {
      shellRevealedRef.current = true
      if (el) {
        el.classList.remove('pointer-events-none')
        el.style.opacity = '1'
      }
      return
    }

    let cancelled = false
    const animation = el.animate([{ opacity: 0 }, { opacity: 1 }], {
      duration: FULLSCREEN_LOADER_HIDE_MS,
      easing: 'ease-in-out',
      fill: 'forwards',
    })
    animation.onfinish = () => {
      if (cancelled) return
      animation.commitStyles()
      animation.cancel()
      shellRevealedRef.current = true
      el.classList.remove('pointer-events-none')
      el.style.opacity = '1'
    }
    return () => {
      cancelled = true
      animation.cancel()
    }
  }, [loaderVisible, shellRef])

  const statusBanner =
    cloudStatusEnabled &&
    !screenshotModeOpen &&
    showCloudStatusToOperator &&
    isLoaderVisible &&
    isStatusSuccess &&
    statusData?.consoleAlertState &&
    statusData.consoleAlertState !== 'operational'
      ? {
          ...getStatusBannerParts(statusData.consoleAlertState, {
            reportTitle: statusData.activeReport?.title,
            startsAt: statusData.activeReport?.startsAt,
            endsAt: statusData.activeReport?.endsAt,
            regionsLine: statusData.regionsLine,
          }),
          href: STATUS_PAGE_URL,
          state: statusData.consoleAlertState,
        }
      : undefined

  return (
    <FullscreenLoader
      isVisible={loaderVisible}
      statusBanner={clientMounted && isLoaderVisible ? statusBanner : undefined}
    />
  )
}

function RootInitialLoadCoordinator({
  children,
}: {
  children: React.ReactNode
}) {
  // Follow the pending navigation target (`s.location.pathname`) rather than
  // `resolvedLocation`: clicking Console from a marketing page should arm the
  // fullscreen loader immediately instead of waiting for chunks + loaders.
  const pathname = useRouterState({
    select: (s) => s.location.pathname,
  })
  const resolvedPathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname,
  })
  const matches = useMatches()
  const { showFullscreenLoader } = useDebugOverrides()
  const embedPlayer = isEmbedPlayerPath(pathname)
  const effectiveMatches =
    resolvedPathname !== undefined && resolvedPathname !== pathname
      ? undefined
      : matches
  const skipStaticLoader = isInitialLoaderSkippedRoute(
    pathname,
    effectiveMatches,
  )
  const needsController =
    !embedPlayer &&
    (showFullscreenLoader ||
      (!skipStaticLoader && !isConsoleRedirectHopPath(pathname)))
  const initialHidden =
    needsController &&
    (showFullscreenLoader ||
      (shouldShowInitialLoaderForPath(pathname, skipStaticLoader) &&
        !hasInitialLoaderCompleted()))
  const shellRef = useRef<HTMLDivElement>(null)

  return (
    <>
      {needsController ? (
        <RootFullscreenLoaderController shellRef={shellRef} />
      ) : null}
      <div
        ref={shellRef}
        className={cn(initialHidden && 'pointer-events-none')}
        style={{ opacity: initialHidden ? 0 : 1 }}
      >
        {children}
      </div>
    </>
  )
}

function RootBrowserApi() {
  useEffect(() => installBrowserApi(), [])
  return null
}

function RootAcquisitionSource() {
  const auth = useAuth()
  const account = auth.account as
    | (Models.User & { impersonatorUserId?: string })
    | undefined
  // Client redirects (e.g. guest console paths to /sign-in) can drop the
  // landing query before the account check settles.
  const [landingUrl] = useState(() =>
    typeof window === 'undefined' ? undefined : new URL(window.location.href),
  )
  const accountId = account?.$id
  const createdAt = account?.$createdAt
  // Retried on verification in case Cloud rejects unverified accounts.
  const emailVerified = account?.emailVerification
  const impersonating = isConsoleImpersonationActive(account)

  useEffect(() => {
    if (!auth.isFetched) return
    if (!accountId) {
      saveReferrerAndUtmSource(landingUrl)
    } else if (!impersonating && createdAt) {
      void linkSignUpSources(createdAt)
    }
  }, [
    auth.isFetched,
    accountId,
    createdAt,
    emailVerified,
    impersonating,
    landingUrl,
  ])

  // A new account records the homepage tests it saw as a guest; retried when
  // the email is verified, in case Cloud rejects the write before.
  const prefs = account?.prefs
  useEffect(() => {
    if (!accountId || impersonating || !createdAt) return
    void recordVisitorAbTests({ $createdAt: createdAt, prefs })
  }, [accountId, createdAt, emailVerified, impersonating, prefs])

  return null
}

function RootAnalyticsTracker() {
  useGlobalAnalyticsTracker()
  return null
}

function RootConsoleRuntimeGate() {
  const isMarketing = useIsMarketingPage()
  if (isMarketing) return null
  return (
    <Suspense fallback={null}>
      <ConsoleRootMountsLazy />
    </Suspense>
  )
}

function RootAppProviders({ children }: { children: React.ReactNode }) {
  const shell = (
    <>
      <RootAppShell>{children}</RootAppShell>
      <ClientOnly>
        <DebugDemoNavigatorMount />
        <DebugMenuMount />
      </ClientOnly>
    </>
  )

  return (
    <AgentChatStateProvider>
      <DocsPreviewProvider>
        <PromoBannerProvider>{shell}</PromoBannerProvider>
      </DocsPreviewProvider>
    </AgentChatStateProvider>
  )
}

const useIsomorphicLayoutEffect =
  typeof document !== 'undefined' ? useLayoutEffect : useEffect

/**
 * Single client-side owner of `html.marketing-document-scroll`.
 * Runs before paint in root tree order (before child scroll effects) and never
 * removes the class in an effect cleanup, so React StrictMode double-effects
 * during dev hydration cannot clamp `window.scrollY` back to 0.
 */
function MarketingDocumentScrollSync() {
  // Match `<MarketingSiteLayoutGate>`: follow the rendered route, not the
  // pending target, so clicking Console/Auth does not flip `html` scroll mode
  // while the old marketing page is still mounted.
  const resolvedPathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const matches = useMatches()
  const { features } = useConsoleProfile()
  const enabled =
    !isEmbedPlayerPath(resolvedPathname) &&
    shouldUseMarketingDocumentScroll({
      marketingEnabled: features.marketing,
      pathname: resolvedPathname,
      matches,
    })

  useIsomorphicLayoutEffect(() => {
    setMarketingDocumentScroll(enabled)
  }, [enabled])

  return null
}

function RootDocument({ children }: { children: React.ReactNode }) {
  // The video player page is embedded on other sites and in the Init page:
  // it renders the player alone, without the site's shell, prompts or trackers.
  const embedPlayer = useRouterState({
    select: (s) => isEmbedPlayerPath(s.location.pathname),
  })
  const router = useRouter()
  // Freeze the SSR `<html>` className after initial mount so React never
  // overwrites imperative `classList` changes (`next-themes`, `THEME_SCRIPT`,
  // `embed-player`, or client-side `marketing-document-scroll` toggles) on
  // subsequent renders. Client-side updates are owned by MarketingDocumentScrollSync.
  const [initialHtmlClassName] = useState(() => {
    const state = router.state
    const pathname = state.resolvedLocation?.pathname ?? state.location.pathname
    if (isEmbedPlayerPath(pathname)) return undefined
    return shouldUseMarketingDocumentScroll({
      marketingEnabled:
        getActiveProfileWithoutDebugOverride().features.marketing,
      pathname,
      matches: state.matches,
    })
      ? MARKETING_DOCUMENT_SCROLL_CLASS
      : undefined
  })
  const [shouldPrefetchLocale] = useState(() => {
    const state = router.state
    const pathname = state.resolvedLocation?.pathname ?? state.location.pathname
    if (isEmbedPlayerPath(pathname)) return false
    const normalized = pathname.replace(/\/+$/, '') || '/'
    // Pages that open on a price, which waits for the visitor's country.
    if (normalized === '/pricing' || normalized === '/products/postgres') {
      return true
    }
    if (normalized === '/' || isRootHomeMatch(state.matches)) return false
    return !isMarketingPage({ pathname: normalized })
  })
  return (
    <html lang="en" className={initialHtmlClassName} suppressHydrationWarning>
      <head>
        <meta charSet="utf-8" />
        <HeadContent />
      </head>
      <body suppressHydrationWarning>
        {/* Publish runtime config to the browser before the app bundle runs.
            Must precede <Scripts /> so module-level config reads see it. */}
        <ScriptOnce>{getRuntimeConfigScript()}</ScriptOnce>
        <ScriptOnce>{getSsrClientIpScript()}</ScriptOnce>
        <ScriptOnce>{getSsrVisitorCountryScript()}</ScriptOnce>
        {shouldPrefetchLocale ? (
          <ScriptOnce>{getLocalePrefetchScript()}</ScriptOnce>
        ) : null}
        <ScriptOnce>{THEME_SCRIPT}</ScriptOnce>
        <ScriptOnce>{PRE_LAUNCH_BOOT_SCRIPT}</ScriptOnce>
        <ScriptOnce>{MARKETING_DISABLED_BOOT_SCRIPT}</ScriptOnce>
        {/* Must run before <Scripts /> so entry/main chunk 404s after deploy can
            auto-recover before the app module graph (and router listeners) load. */}
        <ScriptOnce>{STALE_CHUNK_BOOT_SCRIPT}</ScriptOnce>
        <MarketingDocumentScrollSync />
        {embedPlayer ? (
          <I18nProvider>{children}</I18nProvider>
        ) : (
          <RootSiteDocument>{children}</RootSiteDocument>
        )}
        <Scripts />
      </body>
    </html>
  )
}

/** Everything the site and console render around a page. */
function RootSiteDocument({ children }: { children: React.ReactNode }) {
  return (
    <>
      <DynamicFavicon />
      <ContextualDocumentTitle />
      {/* I18n and the loader sit outside the theme provider. */}
      <I18nProvider>
        {/* Isolated so auth / query / loader updates do not re-render the page. */}
        <RootInitialLoadCoordinator>
          <RootBrowserApi />
          <RootAnalyticsTracker />
          <RootAcquisitionSource />
          <RootThemeProvider>
            <PreLaunchRedirect />
            <MarketingDisabledRedirect />
            <SelfHostedRouteRedirect />
            <AnalyticsSessionPropsSync />
            <PageDirectionProvider>
              <CookieConsentProvider>
                <NavigationHistoryProvider>
                  <RecentResourcesProvider>
                    <RootShellCatchBoundary>
                      <DebugModeProvider>
                        <ScreenshotModeProvider>
                          <ConsoleRightPaneProvider>
                            <RootAppProviders>
                              {children}
                              <ClientOnly>
                                <RootConsoleRuntimeGate />
                              </ClientOnly>
                            </RootAppProviders>
                          </ConsoleRightPaneProvider>
                        </ScreenshotModeProvider>
                      </DebugModeProvider>
                    </RootShellCatchBoundary>
                    <ClientOnly>
                      <DocsContentHmrRefresh />
                    </ClientOnly>
                    <ClientOnly>
                      <OptionalCatchBoundary name="toaster">
                        <Suspense fallback={null}>
                          <ToasterLazy />
                        </Suspense>
                      </OptionalCatchBoundary>
                    </ClientOnly>
                  </RecentResourcesProvider>
                </NavigationHistoryProvider>
              </CookieConsentProvider>
            </PageDirectionProvider>
          </RootThemeProvider>
        </RootInitialLoadCoordinator>
      </I18nProvider>
    </>
  )
}

import {
  lazy,
  ReactNode,
  Suspense,
  useLayoutEffect,
  useRef,
} from 'react'
import { ConsoleHeader, preloadConsoleHeaderData } from './Header'
import type { ConsoleSidebar as ConsoleSidebarComponent } from './Sidebar'
import { ConsoleFooter } from './Footer'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { ConsoleImpersonationBanner } from '@/components/global/shared/ConsoleImpersonationBanner'
import { ProductHuntPromoBanner } from '@/components/global/shared/ProductHuntPromoBanner'
import { Mcp1LaunchBanner } from '@/components/global/shared/Mcp1LaunchBanner'
import { RewindPromoBanner } from '@/components/global/shared/RewindPromoBanner'
import { StartPromoBanner } from '@/components/global/shared/StartPromoBanner'
import { NetworkOfflineCurtain } from '@/components/global/shared/NetworkOfflineCurtain'
import { SkipToContent } from './SkipToContent'
import { APP_HEADER_HEIGHT_VAR } from '@/lib/layout/app-header-height'
import { cn } from '@/lib/utils'
import { useDebugOverrides } from '@/lib/debug-overrides'

// The sidebar stays out of the marketing bundles, so it is code-split. Project
// routes load it in `beforeLoad` (preloadProjectChrome) and render it directly:
// behind Suspense alone it popped in a moment after the page, pushing it right.
let loadedConsoleSidebar: typeof ConsoleSidebarComponent | undefined
const loadConsoleSidebar = () =>
  import('./Sidebar').then((m) => (loadedConsoleSidebar = m.ConsoleSidebar))
const ConsoleSidebarLazy = lazy(() =>
  loadConsoleSidebar().then((ConsoleSidebar) => ({ default: ConsoleSidebar })),
)

/**
 * Loads the project chrome (sidebar, project selector, header data) before a
 * project page renders, so it paints with the page instead of after it.
 */
export async function preloadProjectChrome(): Promise<void> {
  await Promise.all([
    loadedConsoleSidebar ?? loadConsoleSidebar(),
    preloadConsoleHeaderData({ project: true }),
  ])
}

const CloudStatusBannerLazy = lazy(() =>
  import('./CloudStatusBanner').then((m) => ({ default: m.CloudStatusBanner })),
)
const ZeroBannerLazy = lazy(() =>
  import('@/components/global/shared/ZeroBanner').then((m) => ({
    default: m.ZeroBanner,
  })),
)
// Signed-in accounts only: its audience check reads the organization list.
const RoadmapFeedbackBannerLazy = lazy(() =>
  import('@/components/global/shared/RoadmapFeedbackBanner').then((m) => ({
    default: m.RoadmapFeedbackBanner,
  })),
)
const NativeAppBarLazy = lazy(() =>
  import('./NativeAppBar').then((m) => ({ default: m.NativeAppBar })),
)

interface ConsoleLayoutProps {
  /** Main content to render */
  children: ReactNode

  /** Optional sidebar configuration */
  sidebar?: {
    projectId: string
    activeSection: string
    mobileOpen: boolean
    onMobileClose: () => void
    onMenuClick: () => void
  }

  /** Optional left sidebar before main content (e.g. init online participants panel) */
  leftSidebar?: {
    mobileOpen: boolean
    onMobileClose: () => void
    onMenuClick: () => void
    content: ReactNode
  }

  /** ConsoleHeader props */
  header?: {
    projectId?: string
    onCommandCenterOpen?: () => void
    onCreateOrganization?: () => void
    marketingNav?: boolean
    headerTitleSuffix?: string
    centerSearch?: boolean
    centerSearchPlaceholder?: string
  }

  /** Optional strip below impersonation / cloud status, above the main header bar (e.g. {@link HeaderAlertBar}) */
  headerBanner?: ReactNode

  /** Whether to show the footer */
  showFooter?: boolean

  /** Optional footer configuration */
  footer?: {
    expanded?: boolean
    /** When false, omits the top border separator. Defaults to true. */
    separator?: boolean
  }

  /** Whether the main content should have overflow-hidden (for views that manage their own scrolling) */
  fixedLayout?: boolean

  /** Hides the global app header bar (logo, nav, account). Full-screen tool views. */
  hideHeader?: boolean

  /** Custom container class name */
  containerClassName?: string

  /** Optional panel docked to the bottom of the main column (pushes content up) */
  bottomPanel?: ReactNode
}

/**
 * ConsoleLayout - Reusable layout component for all console pages
 *
 * Provides consistent layout structure with:
 * - Sticky header (ConsoleHeader)
 * - Optional sidebar
 * - Scrollable main content area
 * - Optional footer
 *
 * Usage:
 * ```tsx
 * // With sidebar (project scope)
 * <ConsoleLayout
 *   sidebar={{
 *     projectId: "project-id",
 *     activeSection: "databases",
 *     mobileOpen: sidebarOpen,
 *     onMobileClose: () => setSidebarOpen(false),
 *     onMenuClick: () => setSidebarOpen(true),
 *   }}
 *   header={{ projectId: "project-id" }}
 *   showFooter={!hideFooter}
 * >
 *   <Outlet />
 * </ConsoleLayout>
 *
 * // Without sidebar (org/account scope)
 * <ConsoleLayout
 *   header={{
 *     onCommandCenterOpen: () => setOpen(true),
 *     onCreateOrganization: () => setOpen(true),
 *   }}
 *   showFooter
 * >
 *   {children}
 * </ConsoleLayout>
 * ```
 */
export function ConsoleLayout({
  children,
  sidebar,
  leftSidebar,
  header,
  headerBanner,
  showFooter = true,
  footer,
  fixedLayout = false,
  hideHeader = false,
  containerClassName,
  bottomPanel,
}: ConsoleLayoutProps) {
  const hasSidebar = !!sidebar
  const hasLeftSidebar = !!leftSidebar
  const usesSplitMain = fixedLayout || !!bottomPanel
  const layoutContainerClass =
    containerClassName ||
    (hasSidebar || hasLeftSidebar
      ? 'project-layout-container'
      : 'org-layout-container')

  const ConsoleSidebar = loadedConsoleSidebar ?? ConsoleSidebarLazy
  const { account, isAuthenticated } = useAuth()
  const isOperator = isOperatorAccount(account as OperatorAccount | undefined)
  const overrides = useDebugOverrides()

  const showNativeAppBar = overrides.showNativeAppBar
  const showAppHeader = !hideHeader
  const hasHeaderSection = showNativeAppBar || showAppHeader || !!headerBanner

  const containerRef = useRef<HTMLDivElement | null>(null)
  const headerSectionRef = useRef<HTMLDivElement | null>(null)

  // Banners come and go at runtime, so columns that pin under the header read
  // the live height instead of a hard-coded offset. ResizeObserver fires
  // after layout without forcing synchronous reflow during hydration.
  useLayoutEffect(() => {
    const container = containerRef.current
    if (!container) return

    const headerSection = headerSectionRef.current
    if (!headerSection) {
      container.style.setProperty(APP_HEADER_HEIGHT_VAR, '0px')
      return
    }

    let lastHeight = -1
    const applyHeight = (height: number) => {
      const rounded = Math.round(height)
      if (rounded === lastHeight) return
      lastHeight = rounded
      container.style.setProperty(APP_HEADER_HEIGHT_VAR, `${rounded}px`)
    }

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0]
      if (!entry) return
      const borderHeight = entry.borderBoxSize?.[0]?.blockSize
      applyHeight(borderHeight ?? entry.contentRect.height)
    })
    observer.observe(headerSection)
    return () => observer.disconnect()
  }, [hasHeaderSection])

  return (
    <div
      ref={containerRef}
      className={cn(
        'group/console flex h-full flex-col bg-background',
        layoutContainerClass,
      )}
    >
      {/* Sticky header section - takes space in flex layout */}
      {/* z-[110]: above PausedProjectCurtain (z-100) so alerts / exit impersonation stay reachable */}
      {hasHeaderSection && (
        <div
          ref={headerSectionRef}
          data-app-chrome
          className="sticky top-0 z-[110] flex shrink-0 flex-col overflow-visible bg-background"
        >
          {showNativeAppBar ? (
            // The bar's empty frame (h-8 row + py-1.5 + border) holds its place
            // while the chunk loads, so the page does not drop when it lands.
            <Suspense
              fallback={
                <div className="h-[45px] shrink-0 border-b border-border bg-background" />
              }
            >
              <NativeAppBarLazy />
            </Suspense>
          ) : null}
          <div className="shrink-0">
            {isOperator ? (
              <Suspense fallback={null}>
                <CloudStatusBannerLazy />
              </Suspense>
            ) : null}
            <ConsoleImpersonationBanner />
            {isAuthenticated ? (
              <Suspense fallback={null}>
                <ZeroBannerLazy />
              </Suspense>
            ) : null}
            {headerBanner}
            {/* Promos never share the screen with another strip. Only the
                first one shows, and none does while an alert is up, here or in
                the page. A strip that is not showing renders no element.
                Rewind turns into a floating card when it loses its place. */}
            {!hideHeader ? (
              <div className="[&>*+*]:hidden [*+&]:hidden group-has-[main_[data-header-alert]]/console:hidden">
                <RewindPromoBanner />
                <ProductHuntPromoBanner />
                <Mcp1LaunchBanner />
                <StartPromoBanner />
                {isAuthenticated ? (
                  <Suspense fallback={null}>
                    <RoadmapFeedbackBannerLazy />
                  </Suspense>
                ) : null}
              </div>
            ) : null}
          </div>
          {showAppHeader ? (
            <ConsoleHeader
              onMenuClick={sidebar?.onMenuClick ?? leftSidebar?.onMenuClick}
              projectId={header?.projectId}
              onCommandCenterOpen={header?.onCommandCenterOpen}
              onCreateOrganization={header?.onCreateOrganization}
              marketingNav={header?.marketingNav}
              headerTitleSuffix={header?.headerTitleSuffix}
              centerSearch={header?.centerSearch}
              centerSearchPlaceholder={header?.centerSearchPlaceholder}
              hideSearch={showNativeAppBar}
            />
          ) : null}
        </div>
      )}
      {/* After sticky header in DOM: same z-[110] stacks the skip link above the bar; Radix dialogs portaled after #root still cover it at z-[110]. */}
      <SkipToContent />

      {/* Mobile sidebar overlay */}
      {(sidebar?.mobileOpen || leftSidebar?.mobileOpen) && (
        <div
          className="fixed inset-0 z-[120] h-[100dvh] max-h-[100dvh] w-full bg-black/60"
          onClick={() => {
            if (sidebar?.mobileOpen) sidebar.onMobileClose()
            else leftSidebar?.onMobileClose()
          }}
        />
      )}

      {/* Sidebar + content below header. `console-layout-row` lets the
          marketing document-scroll mode lift the overflow clip (styles.css). */}
      <div className="console-layout-row @container flex flex-1 min-h-0 overflow-x-visible overflow-y-hidden">
        {sidebar && (
          <Suspense fallback={null}>
            <ConsoleSidebar
              projectId={sidebar.projectId}
              activeSection={sidebar.activeSection}
              mobileOpen={sidebar.mobileOpen}
              onMobileClose={sidebar.onMobileClose}
            />
          </Suspense>
        )}

        {leftSidebar?.content}

        <main
          id="main-content"
          tabIndex={-1}
          className={cn(
            // Content-width container for resource grids / toolbars. Nearest
            // `@container` for main descendants so queries ignore sidebar width
            // (unlike the layout-row `@container` on the flex parent above).
            '@container flex min-h-0 min-w-0 flex-1 flex-col bg-background outline-none',
            usesSplitMain ? 'overflow-hidden' : 'overflow-x-hidden overflow-y-auto',
          )}
        >
          <div
            className={cn(
              'flex-1',
              usesSplitMain && 'min-h-0',
              usesSplitMain &&
                (fixedLayout ? 'overflow-hidden' : 'overflow-y-auto'),
              fixedLayout && 'flex flex-col',
            )}
          >
            <div
              className={cn(
                usesSplitMain && 'h-full',
                fixedLayout && 'min-h-0 flex flex-col',
              )}
            >
              {children}
            </div>
          </div>
          {bottomPanel}
          {showFooter && (
            <ConsoleFooter
              expanded={footer?.expanded}
              separator={footer?.separator}
            />
          )}
        </main>
      </div>

      <NetworkOfflineCurtain />
    </div>
  )
}

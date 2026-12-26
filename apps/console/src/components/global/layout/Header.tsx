import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { useProjectConnectDialog } from '@/components/pages/projects/$projectId/shared/project-connect-dialog-context'
import { cn } from '@/lib/utils'
import { formatDateMonthYear } from '@/lib/date-utils'
import { Link } from '@tanstack/react-router'
import {
  Search,
  MessageSquare,
  ChevronDown,
  LogOut,
  Menu,
  Copy,
  Check,
  BotMessageSquare,
  Shield,
  ShieldCheck,
  ShieldOff,
  Plus,
  Database,
  Users,
  Folder,
  Zap,
  Globe,
  Gauge,
  GitPullRequest,
  Building2,
  FolderPlus,
  Plug2,
  ArrowUpCircle,
  ArrowLeft,
  PanelsTopLeft,
  TriangleAlert,
  Eye,
  EyeOff,
  Home,
  LayoutDashboard,
  BookOpen,
  Clock,
  MessageSquarePlus,
} from 'lucide-react'
import {
  useAuth,
  isOptionalAuthPage,
} from '@/components/global/auth/RequireAuth'
import { applyScreenshotModeAccount } from '@/lib/screenshot-mode'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import { getConsoleAccountUnauthenticatedError } from '@/lib/console-account-cache'
import { getConsoleAccountQueryRevision } from '@/lib/console-impersonation'
import {
  getConsoleAccountFromCache,
  getConsoleAccountSync,
  isConsoleAccountQuerySettled,
} from '@/lib/react-query/hooks/console-account'
import { resolvePostAuthRedirect } from '@/lib/post-auth-navigation'
import { analyticsAttrs, type AnalyticsActionId } from '@/lib/analytics-actions'
import { useLocation, useNavigate, useParams } from '@tanstack/react-router'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'
import { FULL_ACCESS } from '@/lib/console-roles'
import type {
  ConsoleHeaderData as ConsoleHeaderDataComponent,
  ConsoleHeaderDataSnapshot,
} from './ConsoleHeaderData'
import type { ProjectSelector as ProjectSelectorComponent } from '@/components/pages/projects/$projectId/shared/ProjectSelector'

const DEFAULT_CONSOLE_HEADER_DATA: ConsoleHeaderDataSnapshot = {
  project: undefined,
  orgId: undefined,
  backToOrganizationOrgId: undefined,
  backOrganizationRefused: false,
  access: FULL_ACCESS,
  zeroAccount: false,
  organizationPlan: undefined,
  isPlanFetched: false,
  reviewsEnabled: false,
}
import {
  canShowConnectSection,
  canCreateProject,
  canCreateDatabase,
  canCreateUser,
  canCreateBucket,
  canCreateFunction,
  canCreateSite,
  canWriteTopics,
  canWriteRules,
  canWriteSandboxes,
  canCreateVideo,
  canCreateAnalyticsProperty,
  canWriteMonitors,
  canWriteReviewRepositories,
  canSeeProjectNavItem,
  canShowOrgBillingNav,
} from '@/lib/console-access-checks'
import { VIDEOS_PRODUCT_ICON as VideosIcon } from '@/lib/videos/product-icon'
import { ANALYTICS_PRODUCT_ICON as AnalyticsIcon } from '@/lib/analytics/product-icon'
import { SANDBOXES_PRODUCT_ICON as SandboxesIcon } from '@/lib/sandboxes/product-icon'
import { useAnalytics } from '@/hooks/use-analytics'
import {
  UPGRADE_COLUMN_TEST,
  claimAbTestExposure,
  useAbTestVariant,
} from '@/lib/ab-tests'
import { getUpgradeEntryPoints } from '@/lib/billing/upgrade-analytics'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
} from '@/components/ui/sheet'
import { useKeyboardShortcutsContext } from '@/components/global/providers/keyboard-shortcuts-context'
import { ThemeToggle } from '@/components/global/shared/ThemeToggle'
import { EXPERIMENTS, hasQualityLabel } from '@/lib/experiments'
import { useAgentChat } from '@/components/global/providers/AgentChatContext'
import { isAgentPagePath } from '@/lib/assistant/agent-paths'
import { Button, buttonVariants } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useDebugOverrides } from '@/lib/debug-overrides'
import { isPreLaunchModeEnabled } from '@/lib/pre-launch'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { useTheme } from 'next-themes'
import { getConsoleHeaderLogoClass } from '@/lib/html-theme'
import { ConsoleHeaderLogo } from '@/components/global/shared/ConsoleHeaderLogo'
import { useHalloween } from '@/hooks/use-halloween'
import { useChristmas } from '@/hooks/use-christmas'
import { useHanukkah } from '@/hooks/use-hanukkah'
import { useFourthOfJuly } from '@/hooks/use-fourth-of-july'
import {
  CHRISTMAS_BANNER_ID,
  FOURTH_OF_JULY_BANNER_ID,
  getConsoleBannerById,
  HALLOWEEN_BANNER_ID,
  HANUKKAH_BANNER_ID,
  isConsoleBannerScheduled,
  setDebugConsoleBannerPreviewEnabled,
} from '@/lib/console-banners'
import { AppwriteWordmark } from '@/components/global/shared/AppwriteWordmark'
import { resolveInitHeaderNavCta } from '@/lib/init/events'
import { resolveInitHref } from '@/lib/init/links'
import { usePlatform } from '@/hooks/use-keyboard-shortcuts'
import { formatDisplayKeys } from '@/lib/keyboard-shortcuts/display'
import { ShortcutGlyphs } from '@/components/global/shared/ShortcutGlyphs'
import { BeepHeaderPromo } from '@/components/global/shared/beep-header/BeepHeaderPromo'
import { TerraformPromoPopover } from '@/components/global/shared/TerraformPromoPopover'
import { AGENT_TOGGLE_SHORTCUT_RAW } from '@/lib/assistant/agent-shortcuts'
import { useChangelogNavBadge } from '@/hooks/use-changelog-nav-badge'
import {
  getBlogPageUrl,
  getMarketingPageUrl,
  isMarketingPageExternal,
} from '@/lib/marketing/urls'
import { getAccountMenuLinks } from '@/lib/account-menu-section'
import {
  isMarketingProductsNavItem,
  MarketingProductsMobileNav,
  MarketingProductsNavPopover,
} from '@/components/pages/marketing/MarketingProductsNavMenu'
import {
  isMarketingSolutionsNavItem,
  isSolutionsMarketingPath,
  MarketingSolutionsMobileNav,
  MarketingSolutionsNavPopover,
} from '@/components/pages/marketing/MarketingSolutionsNavMenu'
import { MarketingGitHubStarsLink } from '@/components/pages/marketing/MarketingGitHubStarsLink'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'

// The header data bridge and project selector are code-split away from the
// marketing bundles. Project routes preload them (preloadConsoleHeaderData) and
// they render directly once loaded, so the selector does not pop in.
let loadedConsoleHeaderData: typeof ConsoleHeaderDataComponent | undefined
const loadConsoleHeaderData = () =>
  import('./ConsoleHeaderData').then(
    (m) => (loadedConsoleHeaderData = m.ConsoleHeaderData),
  )
const ConsoleHeaderDataLazy = lazy(() =>
  loadConsoleHeaderData().then((ConsoleHeaderData) => ({
    default: ConsoleHeaderData,
  })),
)
let loadedProjectSelector: typeof ProjectSelectorComponent | undefined
const loadProjectSelector = () =>
  import('@/components/pages/projects/$projectId/shared/ProjectSelector').then(
    (m) => (loadedProjectSelector = m.ProjectSelector),
  )
const ProjectSelectorLazy = lazy(() =>
  loadProjectSelector().then((ProjectSelector) => ({
    default: ProjectSelector,
  })),
)

/** Loads the header's code-split data bridge (and project selector) before render. */
export async function preloadConsoleHeaderData({
  project,
}: {
  project: boolean
}): Promise<void> {
  await Promise.all([
    loadedConsoleHeaderData ?? loadConsoleHeaderData(),
    project ? (loadedProjectSelector ?? loadProjectSelector()) : undefined,
  ])
}

// Same size as the header's icon buttons, so they appear without moving the row.
const HEADER_ICON_PLACEHOLDER = (
  <span aria-hidden className="h-9 w-9 shrink-0" />
)

const PhotoAvatarLazy = lazy(() =>
  import('@/components/global/shared/Avatar').then((m) => ({
    default: m.PhotoAvatar,
  })),
)
const SupportPopoverLazy = lazy(() =>
  import('@/components/global/shared/SupportPopover').then((m) => ({
    default: m.SupportPopover,
  })),
)
const FeedbackDialogLazy = lazy(() =>
  import('@/components/global/shared/FeedbackDialog').then((m) => ({
    default: m.FeedbackDialog,
  })),
)
const ExperimentsPopoverLazy = lazy(() =>
  import('@/components/global/shared/ExperimentsPopover').then((m) => ({
    default: m.ExperimentsPopover,
  })),
)
const NotificationCenterPopoverLazy = lazy(() =>
  import('@/components/global/shared/NotificationCenterPopover').then((m) => ({
    default: m.NotificationCenterPopover,
  })),
)
const ConsoleAccountSwitcherDialogLazy = lazy(() =>
  import('@/components/global/shared/ConsoleAccountSwitcherDialog').then(
    (m) => ({ default: m.ConsoleAccountSwitcherDialog }),
  ),
)
const ImpersonateConsoleUserDialogLazy = lazy(() =>
  import('@/components/global/shared/ImpersonateConsoleUserDialog').then(
    (m) => ({ default: m.ImpersonateConsoleUserDialog }),
  ),
)
const ClaimToUnlockLazy = lazy(() =>
  import('@/components/global/shared/ClaimToUnlock').then((m) => ({
    default: m.ClaimToUnlock,
  })),
)
const HalloweenCobwebsLazy = lazy(() =>
  import('@/components/global/shared/HalloweenCobwebs').then((m) => ({
    default: m.HalloweenCobwebs,
  })),
)
const ChristmasLightsLazy = lazy(() =>
  import('@/components/global/shared/ChristmasLights').then((m) => ({
    default: m.ChristmasLights,
  })),
)
const HanukkahOrnamentsLazy = lazy(() =>
  import('@/components/global/shared/HanukkahOrnaments').then((m) => ({
    default: m.HanukkahOrnaments,
  })),
)
const FourthOfJulyBuntingLazy = lazy(() =>
  import('@/components/global/shared/FourthOfJulyBunting').then((m) => ({
    default: m.FourthOfJulyBunting,
  })),
)

type MarketingHeaderNavItem = {
  label: string
  href: string
  menu?: 'products' | 'solutions'
  hasMenuIndicator?: boolean
}

function getDefaultMarketingHeaderNav(
  copy: ReturnType<typeof useI18n>['catalog']['app']['header']['marketingNav'],
): readonly MarketingHeaderNavItem[] {
  return [
    {
      label: copy.products,
      href: '/products/auth',
      menu: 'products',
    },
    {
      label: copy.solutions,
      href: '/startups',
      menu: 'solutions',
    },
    {
      label: copy.pricing,
      href: '/pricing',
    },
    {
      label: copy.docs,
      href: '/docs',
    },
    {
      label: copy.customers,
      href: '/blog/categories/customer-stories',
    },
    {
      label: copy.blog,
      href: '/blog',
    },
    {
      label: copy.changelog,
      href: '/changelog',
    },
  ] as const
}

function normalizeMarketingNavPath(pathname: string): string {
  return pathname.replace(/\/+$/, '') || '/'
}

function isProductsMarketingPath(pathname: string): boolean {
  const path = normalizeMarketingNavPath(pathname)
  return (
    path === '/products' ||
    path.startsWith('/products/') ||
    path === '/domains' ||
    path.startsWith('/domains/')
  )
}

function getActiveMarketingNavHref(
  pathname: string,
  items: readonly MarketingHeaderNavItem[],
): string | null {
  if (isProductsMarketingPath(pathname)) {
    return items.find((item) => item.menu === 'products')?.href ?? null
  }

  if (isSolutionsMarketingPath(pathname)) {
    return items.find((item) => item.menu === 'solutions')?.href ?? null
  }

  const path = normalizeMarketingNavPath(pathname)
  let bestHref: string | null = null
  let bestLength = 0

  for (const item of items) {
    if (item.menu === 'products') continue
    const href = normalizeMarketingNavPath(item.href)
    if (path !== href && !path.startsWith(`${href}/`)) continue
    if (href.length > bestLength) {
      bestHref = item.href
      bestLength = href.length
    }
  }

  return bestHref
}

function getMarketingNavAnalyticsAction(
  href: string,
): AnalyticsActionId | undefined {
  if (href === '/docs') return 'marketing-nav-docs'
  if (href === '/pricing') return 'marketing-nav-pricing'
  if (href === '/enterprise') return 'marketing-nav-enterprise'
  if (href === '/blog/categories/customer-stories')
    return 'marketing-nav-customers'
  if (href === '/blog') return 'marketing-nav-blog'
  if (href === '/changelog') return 'marketing-nav-changelog'
  return undefined
}

const ACCOUNT_MENU_ITEM_CLASS =
  'flex w-full cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-start text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground'

const HEADER_ICON_LINK_CLASS =
  'flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground'

function MarketingNavLabel({
  label,
  showNewIndicator,
}: {
  label: string
  showNewIndicator?: boolean
}) {
  return (
    <span className="relative">
      {label}
      {showNewIndicator ? (
        <span
          className="absolute -end-1.5 -top-1 size-1.5 rounded-full bg-[var(--brand-cta)]"
          aria-hidden
        />
      ) : null}
    </span>
  )
}

const MARKETING_NAV_LINK_CLASS =
  'link-unstyled inline-flex h-9 items-center gap-1 rounded-md px-2.5 text-start text-[13px] font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground'
const MARKETING_NAV_LINK_ACTIVE_CLASS = 'bg-accent text-foreground'

function marketingNavLinkAria(
  item: MarketingHeaderNavItem,
  showChangelogBadge: boolean,
  changelogAriaLabel: string,
) {
  return item.href === '/changelog' && showChangelogBadge
    ? { 'aria-label': changelogAriaLabel }
    : {}
}

function MarketingNavItemLabel({
  item,
  showChangelogBadge,
}: {
  item: MarketingHeaderNavItem
  showChangelogBadge: boolean
}) {
  return (
    <MarketingNavLabel
      label={item.label}
      showNewIndicator={item.href === '/changelog' && showChangelogBadge}
    />
  )
}

function MarketingNavLink({
  item,
  showChangelogBadge,
  changelogAriaLabel,
  isActive,
  className,
}: {
  item: MarketingHeaderNavItem
  showChangelogBadge: boolean
  changelogAriaLabel: string
  isActive: boolean
  className?: string
}) {
  const navAnalytics = getMarketingNavAnalyticsAction(item.href)
  const linkProps = {
    className: cn(
      MARKETING_NAV_LINK_CLASS,
      isActive && MARKETING_NAV_LINK_ACTIVE_CLASS,
      className,
    ),
    'aria-current': isActive ? ('page' as const) : undefined,
    ...(navAnalytics ? analyticsAttrs(navAnalytics) : {}),
    ...marketingNavLinkAria(item, showChangelogBadge, changelogAriaLabel),
  }
  const label = (
    <MarketingNavItemLabel
      item={item}
      showChangelogBadge={showChangelogBadge}
    />
  )

  if (item.href.startsWith('http://') || item.href.startsWith('https://')) {
    return (
      <a href={item.href} {...linkProps}>
        {label}
      </a>
    )
  }

  return (
    <Link to={item.href} activeOptions={{ exact: true }} {...linkProps}>
      {label}
    </Link>
  )
}

function MarketingMobileNavLink({
  item,
  showChangelogBadge,
  changelogAriaLabel,
  isActive,
}: {
  item: MarketingHeaderNavItem
  showChangelogBadge: boolean
  changelogAriaLabel: string
  isActive: boolean
}) {
  const navAnalytics = getMarketingNavAnalyticsAction(item.href)
  const linkProps = {
    className: cn(
      'link-unstyled flex h-10 w-full items-center justify-start rounded-md px-3 text-start text-[13px] font-medium text-muted-foreground transition-colors hover:bg-accent hover:text-foreground',
      isActive && MARKETING_NAV_LINK_ACTIVE_CLASS,
    ),
    'aria-current': isActive ? ('page' as const) : undefined,
    ...(navAnalytics ? analyticsAttrs(navAnalytics) : {}),
    ...marketingNavLinkAria(item, showChangelogBadge, changelogAriaLabel),
  }
  const label = (
    <MarketingNavItemLabel
      item={item}
      showChangelogBadge={showChangelogBadge}
    />
  )

  return (
    <SheetClose asChild>
      {item.href.startsWith('http://') || item.href.startsWith('https://') ? (
        <a href={item.href} {...linkProps}>
          {label}
        </a>
      ) : (
        <Link to={item.href} activeOptions={{ exact: true }} {...linkProps}>
          {label}
        </Link>
      )}
    </SheetClose>
  )
}

interface ConsoleHeaderProps {
  onMenuClick?: () => void
  className?: string
  projectId?: string
  onCommandCenterOpen?: () => void
  onCreateOrganization?: () => void
  marketingNav?: boolean | readonly MarketingHeaderNavItem[]
  /** Shown after the wordmark, e.g. "Docs" renders as "| Docs". */
  headerTitleSuffix?: string
  /** Wide search field centered in the header instead of marketing links. */
  centerSearch?: boolean
  /** Placeholder for search when {@link centerSearch} is enabled. */
  centerSearchPlaceholder?: string
  /** When true, search is hidden (e.g. when native app bar is shown above) */
  hideSearch?: boolean
}

/** Survives header remounts: fade once on first reveal, then keep the last auth UI. */
const marketingHeaderAuthSnapshot = {
  revealed: false,
  authenticated: false,
  playedFade: false,
}

export function ConsoleHeader({
  onMenuClick,
  className,
  projectId,
  onCommandCenterOpen,
  onCreateOrganization,
  marketingNav,
  headerTitleSuffix,
  centerSearch = false,
  centerSearchPlaceholder,
  hideSearch = false,
}: ConsoleHeaderProps) {
  const { openCommandCenter: contextOpenCommandCenter } =
    useKeyboardShortcutsContext()
  const { toggleChat, requestCreateAgent } = useAgentChat()
  const queryClient = useQueryClient()
  const {
    account,
    signOut,
    isAuthenticated,
    isFetched: isAuthFetched,
  } = useAuth()
  const headerAccount = applyScreenshotModeAccount(
    (account as Models.User | undefined) ??
      (getConsoleAccountFromCache(queryClient) as Models.User | undefined) ??
      getConsoleAccountSync(),
  )
  const operatorAccount = headerAccount as OperatorAccount | undefined
  const showAdminSection = isOperatorAccount(operatorAccount)
  const location = useLocation()
  const navigate = useNavigate()
  const params = useParams({ strict: false })
  const [copiedField, setCopiedField] = useState<string | null>(null)
  const [impersonateDialogOpen, setImpersonateDialogOpen] = useState(false)
  const [switchAccountDialogOpen, setSwitchAccountDialogOpen] = useState(false)
  const [feedbackDialogOpen, setFeedbackDialogOpen] = useState(false)
  const projectConnectDialog = useProjectConnectDialog()
  const [themeMounted, setThemeMounted] = useState(false)
  const { theme, resolvedTheme } = useTheme()

  useEffect(() => {
    if (
      getConsoleHeaderLogoClass(theme, resolvedTheme, true) !==
      getConsoleHeaderLogoClass(theme, resolvedTheme, false)
    ) {
      setThemeMounted(true)
    }
  }, [theme, resolvedTheme])

  const headerLogoClassName = getConsoleHeaderLogoClass(
    theme,
    resolvedTheme,
    themeMounted,
  )

  // Use prop if provided, otherwise fall back to context
  const openCommandCenter = onCommandCenterOpen || contextOpenCommandCenter

  // Check if we're on the org overview (no projectId)
  const isOrgOverview = !projectId

  const orgIdFromRoute = params?.orgId as string | undefined
  const preferredOrgId = headerAccount?.prefs?.organization as
    | string
    | undefined
  const isAccountScope = location.pathname.startsWith('/account')
  const isAgentScope = isAgentPagePath(location.pathname)
  const shouldValidateBackOrganizationLink =
    (isAccountScope || isAgentScope) && !!headerAccount
  const needsConsoleHeaderData = Boolean(projectId || headerAccount)
  const ConsoleHeaderDataBridge =
    loadedConsoleHeaderData ?? ConsoleHeaderDataLazy
  const ProjectSelector = loadedProjectSelector ?? ProjectSelectorLazy
  const [consoleHeaderData, setConsoleHeaderData] =
    useState<ConsoleHeaderDataSnapshot>(DEFAULT_CONSOLE_HEADER_DATA)
  const activeConsoleData = needsConsoleHeaderData
    ? consoleHeaderData
    : DEFAULT_CONSOLE_HEADER_DATA
  const project = activeConsoleData.project
  const orgId = projectId
    ? (project?.teamId ?? undefined)
    : (activeConsoleData.orgId ?? orgIdFromRoute ?? preferredOrgId)
  const backToOrganizationOrgId = shouldValidateBackOrganizationLink
    ? activeConsoleData.backToOrganizationOrgId
    : orgId
  const backOrganizationRefused = activeConsoleData.backOrganizationRefused
  const access = activeConsoleData.access
  const zeroAccount = activeConsoleData.zeroAccount
  const organizationPlan = activeConsoleData.organizationPlan
  const isPlanFetched = activeConsoleData.isPlanFetched
  const reviewsEnabled = activeConsoleData.reviewsEnabled
  const { features, isCloud } = useConsoleProfile()
  const { catalog } = useI18n()
  const headerCopy = catalog.app.header
  const resolvedCenterSearchPlaceholder =
    centerSearchPlaceholder ?? headerCopy.centerSearchPlaceholder
  const supportsMultiTenancy = features.multiTenancy
  const overrides = useDebugOverrides()
  const preLaunch = isPreLaunchModeEnabled()
  const inAppMarketingNav = Boolean(marketingNav) && !preLaunch
  const defaultMarketingHeaderNav = getDefaultMarketingHeaderNav(
    headerCopy.marketingNav,
  )
  const marketingNavItems = (
    marketingNav === true
      ? defaultMarketingHeaderNav
      : marketingNav
        ? marketingNav
        : []
  ).map((item) => {
    if (item.href === '/blog') {
      return { ...item, href: getBlogPageUrl('/blog', inAppMarketingNav) }
    }
    if (item.href === '/blog/categories/customer-stories') {
      return {
        ...item,
        href: getBlogPageUrl('/blog/categories/customer-stories', inAppMarketingNav),
      }
    }
    if (item.href === '/docs') {
      return { ...item, href: getMarketingPageUrl('/docs', inAppMarketingNav) }
    }
    if (item.href === '/changelog') {
      return {
        ...item,
        href: getMarketingPageUrl('/changelog', inAppMarketingNav),
      }
    }
    return item
  })
  const activeMarketingNavHref = getActiveMarketingNavHref(
    location.pathname,
    marketingNavItems,
  )
  const showMarketingNav = marketingNavItems.length > 0 && !preLaunch
  const showAgent = features.agent && !showMarketingNav && !preLaunch
  const showNotifications = !showMarketingNav && !preLaunch
  const showConnectAndCreate = canShowConnectSection(access, features)
  const t = useT()
  const canCreateProjectFlag =
    canCreateProject(access, features) && !zeroAccount
  const canCreateDatabaseFlag = canCreateDatabase(access, features)
  const canCreateUserFlag = canCreateUser(access, features)
  const canCreateBucketFlag = canCreateBucket(access, features)
  const canCreateFunctionFlag = canCreateFunction(access, features)
  const canCreateSiteFlag = canCreateSite(access, features)
  const canCreateTopicFlag = canWriteTopics(access, features)
  const canCreateFirewallRuleFlag = canWriteRules(access, features)
  // Newer products show here where the sidebar shows them
  const showSandboxes =
    features.sandboxes && canSeeProjectNavItem(access, features, 'sandboxes')
  const canCreateSandboxFlag = canWriteSandboxes(access, features)
  const showVideos = canSeeProjectNavItem(access, features, 'videos')
  const canCreateVideoFlag = canCreateVideo(access, features)
  const showAnalytics =
    features.analytics && canSeeProjectNavItem(access, features, 'analytics')
  const canCreateAnalyticsPropertyFlag = canCreateAnalyticsProperty(
    access,
    features,
  )
  const showMonitors = canSeeProjectNavItem(access, features, 'monitors')
  const canCreateMonitorFlag = canWriteMonitors(access, features)
  const showReviews =
    reviewsEnabled && canSeeProjectNavItem(access, features, 'reviews')
  const canAddReviewRepositoryFlag = canWriteReviewRepositories(
    access,
    features,
  )

  const selfService = organizationPlan?.selfService !== false

  const copyToClipboard = (text: string, field: string) => {
    navigator.clipboard.writeText(text)
    setCopiedField(field)
    setTimeout(() => setCopiedField(null), 2000)
  }

  // Get user display name (prefer name, fallback to email)
  const displayName =
    headerAccount?.name || headerAccount?.email || headerCopy.accountMenu.user
  const userEmail = headerAccount?.email || ''
  const accountId = headerAccount?.$id || ''

  // Format member since date using consistent formatting
  // Account registration can be in various formats (Unix timestamp, ISO string, etc.)
  const memberSince = formatDateMonthYear(
    headerAccount?.registration || headerAccount?.$createdAt,
  )

  const is2FAEnabled = headerAccount?.mfa === true

  const isPasswordPwned = headerAccount?.passwordPwned === true
  const twoFactorLabel = is2FAEnabled
    ? headerCopy.accountMenu.twoFactorEnabled
    : headerCopy.accountMenu.twoFactorDisabled
  // Icons sit in spans: menu items turn off pointer events on SVGs, which
  // would keep their tooltips from opening.
  const accountIdentity = (
    <div className="flex w-full items-center gap-3">
      <div className="min-w-0 flex-1">
        <p className="flex items-center gap-1.5 text-[13px] font-medium text-foreground">
          <span className="truncate">{displayName}</span>
          {isPasswordPwned && (
            <Tooltip>
              <TooltipTrigger asChild>
                <span
                  role="img"
                  aria-label={headerCopy.accountMenu.passwordBreached}
                  className="inline-flex shrink-0"
                >
                  <TriangleAlert className="h-3.5 w-3.5 text-red-500" />
                </span>
              </TooltipTrigger>
              <TooltipContent>
                <p className="text-xs">
                  {headerCopy.accountMenu.passwordBreached}
                </p>
              </TooltipContent>
            </Tooltip>
          )}
        </p>
        {userEmail && (
          <p className="truncate text-[12px] text-muted-foreground">
            {userEmail}
          </p>
        )}
      </div>
      {features.accountMfa && (
        <Tooltip>
          <TooltipTrigger asChild>
            <span
              role="img"
              aria-label={twoFactorLabel}
              className="inline-flex shrink-0"
            >
              {is2FAEnabled ? (
                <ShieldCheck className="h-4 w-4 text-emerald-500" />
              ) : (
                <ShieldOff className="h-4 w-4 text-muted-foreground" />
              )}
            </span>
          </TooltipTrigger>
          <TooltipContent>
            <p className="text-xs">{twoFactorLabel}</p>
          </TooltipContent>
        </Tooltip>
      )}
    </div>
  )

  const hasSidebar = !isOrgOverview
  const showBackToOrganization =
    (isAccountScope || isAgentScope) && Boolean(backToOrganizationOrgId)
  const isInitScope =
    (features.init || preLaunch) && location.pathname === '/init'
  const initHeaderNavCta = isInitScope
    ? resolveInitHeaderNavCta({ currentDay: overrides.mockInitCurrentDay })
    : null
  const resolvedInitHeaderNavCta = initHeaderNavCta
    ? (() => {
        const href = initHeaderNavCta.href ?? initHeaderNavCta.to
        const resolved = resolveInitHref(href, preLaunch)
        if (!resolved) return null
        return {
          label: initHeaderNavCta.label,
          href: resolved.href,
          external: resolved.external || Boolean(initHeaderNavCta.external),
        }
      })()
    : null
  const isOptionalAuth = isOptionalAuthPage(location.pathname)
  const optionalAuthResolved =
    isAuthFetched ||
    isConsoleAccountQuerySettled(queryClient) ||
    !!headerAccount ||
    getConsoleAccountUnauthenticatedError(getConsoleAccountQueryRevision()) !==
      undefined
  const playAccountFadeRef = useRef(false)
  if (typeof window !== 'undefined' && optionalAuthResolved) {
    if (!marketingHeaderAuthSnapshot.playedFade) {
      playAccountFadeRef.current = true
      marketingHeaderAuthSnapshot.playedFade = true
    }
    marketingHeaderAuthSnapshot.revealed = true
    marketingHeaderAuthSnapshot.authenticated = Boolean(
      isAuthenticated || headerAccount,
    )
  }
  const authAlreadyRevealed = marketingHeaderAuthSnapshot.revealed
  const fadeInAccountCluster = playAccountFadeRef.current
  const optionalAuthPending =
    isOptionalAuth && !optionalAuthResolved && !authAlreadyRevealed
  const headerAuthenticated =
    isAuthenticated ||
    !!headerAccount ||
    (authAlreadyRevealed && marketingHeaderAuthSnapshot.authenticated)
  // The pending pathname changes before this header unmounts on auth navigation.
  const showGuestHeader = !headerAuthenticated
  const authRedirect = resolvePostAuthRedirect(location.pathname)
  const showMarketingLinks = showMarketingNav && !centerSearch
  // Only show upgrade when current plan cost is 0 (free); hide when already on a paid plan.
  // Wait for plan fetch so we do not flash the button while price is still unknown.
  // Marketing layout defers the control to @[1720px] so the centered nav stays clear.
  const showUpgradeButton =
    !preLaunch &&
    features.billing &&
    orgId &&
    isPlanFetched &&
    selfService &&
    (organizationPlan?.price ?? 0) === 0
  // The upgrade experiment tests the plan usage column on the projects list
  // against this button, for Free organizations whose members see billing.
  const upgradeVariant = useAbTestVariant(UPGRADE_COLUMN_TEST, accountId)
  const inUpgradeExperiment =
    !!showUpgradeButton &&
    !!accountId &&
    getPlanNameFromTier(organizationPlan?.$id) === 'free' &&
    organizationPlan?.usagePerProject !== true &&
    canShowOrgBillingNav(access, features)
  const showHeaderUpgrade =
    showUpgradeButton &&
    (!inUpgradeExperiment || getUpgradeEntryPoints(upgradeVariant).header)
  const { track } = useAnalytics()
  useEffect(() => {
    if (!inUpgradeExperiment || !claimAbTestExposure(UPGRADE_COLUMN_TEST)) return
    // Plausible groups custom events by `action`, not by name.
    track('Experiment Exposed', {
      action: 'experiment-exposed',
      experiment: UPGRADE_COLUMN_TEST.id,
      variant: upgradeVariant,
    })
  }, [inUpgradeExperiment, upgradeVariant, track])
  const showChangelogBadge = useChangelogNavBadge((account as Models.User | undefined)?.$id)
  // Cloud: in-app marketing pages. Self-hosted: appwrite.io.
  const accountMenuMarketingLocal = features.marketing && !preLaunch
  const docsHref = getMarketingPageUrl('/docs', accountMenuMarketingLocal)
  const changelogHref = getMarketingPageUrl(
    '/changelog',
    accountMenuMarketingLocal,
  )
  const homeHref = getMarketingPageUrl('/home', accountMenuMarketingLocal)
  const marketingNavLinksExternal = isMarketingPageExternal(
    accountMenuMarketingLocal,
  )
  // The account menu links elsewhere: drop the entry for the page you are on.
  const accountMenuLinks = getAccountMenuLinks(location.pathname)
  const { isScreenshotModeActive } = useScreenshotMode()
  const showExperiments =
    !isScreenshotModeActive &&
    EXPERIMENTS.length > 0 &&
    hasQualityLabel(headerAccount?.labels)
  const showCenterSearch = centerSearch && !hideSearch && !preLaunch
  const showRightSearch = !hideSearch && !centerSearch && !preLaunch
  const { modKey: searchModKey, isMac } = usePlatform()
  const agentToggleShortcutKeys = formatDisplayKeys(
    AGENT_TOGGLE_SHORTCUT_RAW,
    isMac,
  )
  const logoColumnWidth = showMarketingNav ? 158 : 60
  const halloween = useHalloween()
  const christmas = useChristmas()
  const hanukkah = useHanukkah()
  const fourthOfJuly = useFourthOfJuly()
  const holidayBannerIds = [
    halloween && HALLOWEEN_BANNER_ID,
    christmas && CHRISTMAS_BANNER_ID,
    hanukkah && HANUKKAH_BANNER_ID,
    fourthOfJuly && FOURTH_OF_JULY_BANNER_ID,
  ].filter((id) => id !== false)
  const dismissBanner = useLazyDismissConsoleBanner()
  const hideHolidayDecorations = () => {
    for (const id of holidayBannerIds) {
      // A debug preview ignores dismissal, so turn it off; dismissing a
      // previewed holiday would also hide it when it comes around for real.
      setDebugConsoleBannerPreviewEnabled(id, false)
      // Schedules never overlap, so at most one dismissal is sent.
      if (isConsoleBannerScheduled(getConsoleBannerById(id)!)) {
        dismissBanner.mutate(id)
      }
    }
  }

  return (
    <div className="@container relative w-full overflow-visible">
      <header
        className={cn(
          'h-14 min-h-14 items-center gap-1 overflow-visible border-b border-border bg-background @[640px]:gap-2',
          'ps-2 pe-2 @[390px]:ps-3 @[390px]:pe-3 @[640px]:ps-4 @[640px]:pe-4 @[1000px]:pe-6',
          // Equal side columns keep the marketing nav centered whether the right
          // cluster is Sign in/up or search + account actions.
          showMarketingLinks
            ? 'grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)]'
            : 'relative flex flex-wrap justify-between',
          !showMarketingNav && '@[1024px]:ps-0',
          className,
        )}
      >
        {/* Left: Menu + Logo (+ nav border when project) + Project Selector */}
        <div
          className={cn(
            'flex min-w-0 items-center gap-1.5 overflow-visible @[640px]:gap-2',
            showMarketingLinks ? 'justify-self-start' : 'flex-1',
          )}
        >
          {/* Mobile menu button - only show when in project context and sidebar is hidden */}
          {onMenuClick ? (
            <button
              type="button"
              onClick={onMenuClick}
              className="flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[1024px]:hidden"
              aria-label={headerCopy.actions.openNavigation}
            >
              <Menu className="h-5 w-5" />
            </button>
          ) : null}

          {showMarketingLinks ? (
            <Sheet>
              <SheetTrigger asChild>
                <button
                  type="button"
                  className="flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[1280px]:hidden"
                  aria-label={headerCopy.actions.openWebsiteNavigation}
                >
                  <Menu className="h-4 w-4" />
                </button>
              </SheetTrigger>
              <SheetContent side="left" className="w-[300px] p-0">
                <SheetHeader className="shrink-0 border-b border-border px-4 py-4">
                  <SheetTitle className="text-start">
                    <AppwriteWordmark className="h-5" aria-label="Appwrite" />
                  </SheetTitle>
                </SheetHeader>
                {/* The sheet is a fixed, full-height flex column with no scroll
                    port of its own, so the nav owns the overflow - otherwise the
                    expanded Products panel runs past the viewport unreachably.
                    Block, not flex: as flex items the h-10 rows shrink to fit a
                    short viewport instead of letting the nav scroll. */}
                <nav
                  className="overlay-scrollbar overscroll-y-contain min-h-0 flex-1 overflow-y-auto p-2 text-start"
                  aria-label={headerCopy.marketingNav.websiteNavigation}
                >
                  {marketingNavItems.map((item) =>
                    isMarketingProductsNavItem(item) ? (
                      <MarketingProductsMobileNav
                        key={item.label}
                        isActive={item.href === activeMarketingNavHref}
                      />
                    ) : isMarketingSolutionsNavItem(item) ? (
                      <MarketingSolutionsMobileNav
                        key={item.label}
                        isActive={item.href === activeMarketingNavHref}
                      />
                    ) : (
                      <MarketingMobileNavLink
                        key={item.label}
                        item={item}
                        isActive={item.href === activeMarketingNavHref}
                        showChangelogBadge={showChangelogBadge}
                        changelogAriaLabel={
                          headerCopy.marketingNav.changelogNewUpdatesAria
                        }
                      />
                    ),
                  )}
                  <MarketingGitHubStarsLink mobile />
                </nav>
              </SheetContent>
            </Sheet>
          ) : null}

          {/* Logo - 60px column matches collapsed nav; never shifts; optional spacer + border continues from nav */}
          {(() => {
            const linkOrgId =
              project?.teamId ||
              (headerAccount?.prefs?.organization as string | undefined)
            const logoDestination = preLaunch
              ? ({ to: '/init' } as const)
              : showMarketingNav
                ? ({ to: '/' } as const)
                : showGuestHeader && features.init
                  ? ({ to: '/init' } as const)
                  : linkOrgId
                    ? ({
                        to: '/organizations/$orgId',
                        params: { orgId: linkOrgId },
                      } as const)
                    : ({ to: '/console' } as const)
            const logoLink = (childClassName?: string) => (
              <Link
                {...logoDestination}
                aria-label="Appwrite"
                className={cn(
                  'group inline-flex shrink-0 items-center justify-center rounded-lg transition-transform duration-150 ease-out active:scale-[0.94] active:bg-muted/40 motion-reduce:active:scale-100 motion-reduce:active:bg-transparent focus:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1 focus-visible:ring-offset-background',
                  showMarketingNav ? 'h-10 w-auto px-0 @[390px]:px-2' : 'size-10',
                  childClassName,
                )}
              >
                {showMarketingNav ? (
                  <AppwriteWordmark
                    className="h-4 transition-transform duration-150 ease-out group-hover:scale-[1.02] @[390px]:h-5"
                    aria-label="Appwrite"
                  />
                ) : (
                  <ConsoleHeaderLogo
                    className={cn(
                      'transition-transform duration-150 ease-out group-hover:scale-[1.04]',
                      headerLogoClassName,
                    )}
                  />
                )}
              </Link>
            )

            if (showMarketingNav) {
              return (
                <div className="flex min-w-0 items-center gap-2">
                  {logoLink()}
                  {headerTitleSuffix ? (
                    <>
                      <span
                        className="hidden shrink-0 text-[15px] text-muted-foreground/40 @[640px]:inline"
                        aria-hidden
                      >
                        |
                      </span>
                      <span className="hidden truncate text-[13px] font-medium text-muted-foreground @[640px]:inline">
                        {headerTitleSuffix}
                      </span>
                    </>
                  ) : null}
                </div>
              )
            }

            if (hasSidebar) {
              return (
                <>
                  {/* Desktop: 60px logo column, border continues from nav */}
                  <div
                    className="hidden h-14 shrink-0 items-center justify-center border-e border-border @[1024px]:flex"
                    style={{ width: logoColumnWidth }}
                  >
                    {logoLink()}
                  </div>
                  {/* Mobile */}
                  {logoLink('@[1024px]:hidden')}
                </>
              )
            }

            /* Org: same 60px column */
            return (
              <>
                <div
                  className="hidden h-14 shrink-0 items-center justify-center @[1024px]:flex"
                  style={{ width: logoColumnWidth }}
                >
                  {logoLink()}
                </div>
                {logoLink('@[1024px]:hidden')}
              </>
            )
          })()}

          {/* Account / agent scope quick return */}
          {showBackToOrganization && backToOrganizationOrgId ? (
            <Button
              asChild
              variant="ghost"
              size="sm"
              className="hidden h-9 shrink-0 gap-1.5 px-2.5 text-[13px] @[850px]:inline-flex"
            >
              {backOrganizationRefused ? (
                <Link to="/console">
                  <ArrowLeft className="h-4 w-4" />
                  {headerCopy.actions.backToOrganization}
                </Link>
              ) : (
                <Link
                  to="/organizations/$orgId"
                  params={{ orgId: backToOrganizationOrgId }}
                >
                  <ArrowLeft className="h-4 w-4" />
                  {headerCopy.actions.backToOrganization}
                </Link>
              )}
            </Button>
          ) : null}

          {/* Init scope exit / try CTA */}
          {resolvedInitHeaderNavCta ? (
            <Button
              asChild
              variant="ghost"
              size="sm"
              className="hidden h-9 shrink-0 gap-1.5 px-2.5 text-[13px] @[850px]:inline-flex"
            >
              {initHeaderNavCta?.to && !resolvedInitHeaderNavCta.external ? (
                <Link to={initHeaderNavCta.to}>
                  <ArrowLeft className="h-4 w-4" />
                  {resolvedInitHeaderNavCta.label}
                </Link>
              ) : (
                <a
                  href={resolvedInitHeaderNavCta.href}
                  target={
                    resolvedInitHeaderNavCta.external ? '_blank' : undefined
                  }
                  rel={
                    resolvedInitHeaderNavCta.external
                      ? 'noopener noreferrer'
                      : undefined
                  }
                >
                  <ArrowLeft className="h-4 w-4" />
                  {resolvedInitHeaderNavCta.label}
                </a>
              )}
            </Button>
          ) : null}

          {/* Project Selector - only show when in project context */}
          {!isOrgOverview && !preLaunch && (
            <>
              {/* Project Selector */}
              <div className="hidden min-w-0 overflow-visible @[700px]:block">
                <Suspense fallback={null}>
                  <ProjectSelector
                    projectId={projectId}
                    className="max-w-full min-w-0"
                    onCreateOrganization={onCreateOrganization}
                  />
                </Suspense>
              </div>

              {/* Connect button - only owners/developers; always visible regardless of project state */}
              {showConnectAndCreate && projectId && (
                <TerraformPromoPopover
                  projectId={projectId}
                  // Same test as `isProjectActivated`, without its imports.
                  activated={Boolean(project?.firstAccessedAt)}
                  connectOpen={projectConnectDialog?.isOpen ?? false}
                  onSetUp={() => projectConnectDialog?.openConnect('terraform')}
                >
                  <button
                    type="button"
                    {...analyticsAttrs('connect-project')}
                    className="flex h-9 shrink-0 items-center justify-center gap-1.5 rounded-md border border-border bg-background px-2.5 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground cursor-pointer hidden @[700px]:flex text-[13px]"
                    onClick={() => projectConnectDialog?.openConnect()}
                  >
                    <Plug2 className="h-4 w-4" />
                    {headerCopy.actions.connect}
                  </button>
                </TerraformPromoPopover>
              )}

              {/* Create Button - only owners and developers */}
              {showConnectAndCreate && (
                <div className="hidden @[700px]:block shrink-0">
                  <DropdownMenu>
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <DropdownMenuTrigger asChild>
                          <button
                            {...analyticsAttrs('header-create-menu')}
                            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-border bg-background text-muted-foreground transition-colors hover:bg-accent hover:text-foreground cursor-pointer"
                          >
                            <Plus className="h-4 w-4" />
                          </button>
                        </DropdownMenuTrigger>
                      </TooltipTrigger>
                      <TooltipContent>
                        <p>{headerCopy.actions.create}</p>
                      </TooltipContent>
                    </Tooltip>
                    <DropdownMenuContent align="start" className="w-56">
                      {!canCreateProjectFlag ? (
                        <Tooltip>
                          <TooltipTrigger asChild>
                            <span className="block">
                              <DropdownMenuItem
                                disabled
                                className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                              >
                                <FolderPlus className="h-4 w-4" />
                                <span>{headerCopy.createMenu.newProject}</span>
                              </DropdownMenuItem>
                            </span>
                          </TooltipTrigger>
                          <TooltipContent>
                            <p>
                              {zeroAccount
                                ? t(
                                    'Claim this project to create more projects',
                                  )
                                : headerCopy.permissions.createProjects}
                            </p>
                          </TooltipContent>
                        </Tooltip>
                      ) : (
                        <DropdownMenuItem
                          {...analyticsAttrs('create-project')}
                          onClick={() => {
                            const orgId =
                              project?.teamId ||
                              (headerAccount?.prefs?.organization as
                                | string
                                | undefined)
                            if (orgId) {
                              navigate({
                                to: '/organizations/$orgId',
                                params: { orgId },
                                search: { create: 'project' },
                              })
                            }
                          }}
                          className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                        >
                          <FolderPlus className="h-4 w-4" />
                          <span>{headerCopy.createMenu.newProject}</span>
                        </DropdownMenuItem>
                      )}
                      {supportsMultiTenancy && zeroAccount && (
                        <Suspense fallback={null}>
                          <ClaimToUnlockLazy
                            locked
                            reason={t(
                              'Claim this project to create organizations',
                            )}
                          >
                            <DropdownMenuItem
                              disabled
                              className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                            >
                              <Building2 className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newOrganization}</span>
                            </DropdownMenuItem>
                          </ClaimToUnlockLazy>
                        </Suspense>
                      )}
                      {supportsMultiTenancy && !zeroAccount && (
                        <DropdownMenuItem
                          {...analyticsAttrs('create-organization')}
                          onClick={() => {
                            const orgId =
                              project?.teamId ||
                              (headerAccount?.prefs?.organization as
                                | string
                                | undefined)
                            void import('@/lib/open-create-organization-flow').then(
                              ({ openCreateOrganizationFlow }) => {
                                openCreateOrganizationFlow(navigate, {
                                  onCreateOrganization,
                                  orgId,
                                })
                              },
                            )
                          }}
                          className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                        >
                          <Building2 className="h-4 w-4" />
                          <span>{headerCopy.createMenu.newOrganization}</span>
                        </DropdownMenuItem>
                      )}
                      {showAgent ? (
                        <DropdownMenuItem
                          {...analyticsAttrs('create-agent')}
                          onClick={() => {
                            requestCreateAgent()
                          }}
                          className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                        >
                          <BotMessageSquare className="h-4 w-4" />
                          <span>{headerCopy.createMenu.newAgent}</span>
                        </DropdownMenuItem>
                      ) : null}

                      {projectId && (
                        <>
                          <DropdownMenuSeparator />
                          {/* Resources Category */}
                          <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                            {headerCopy.createMenu.buildSection}
                          </DropdownMenuLabel>
                          {!canCreateDatabaseFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <Database className="h-4 w-4" />
                                    <span>
                                      {headerCopy.createMenu.newDatabase}
                                    </span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createDatabases}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-database')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/databases',
                                  params: { projectId },
                                  search: { create: 'database' },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <Database className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newDatabase}</span>
                            </DropdownMenuItem>
                          )}
                          {!canCreateUserFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <Users className="h-4 w-4" />
                                    <span>{headerCopy.createMenu.newUser}</span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createUsers}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-user')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/auth/users',
                                  params: { projectId },
                                  search: { create: 'user' },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <Users className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newUser}</span>
                            </DropdownMenuItem>
                          )}
                          {!canCreateBucketFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <Folder className="h-4 w-4" />
                                    <span>
                                      {headerCopy.createMenu.newBucket}
                                    </span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createBuckets}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-bucket')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/storage',
                                  params: { projectId },
                                  search: { create: 'bucket' },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <Folder className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newBucket}</span>
                            </DropdownMenuItem>
                          )}
                          {!canCreateFunctionFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <Zap className="h-4 w-4" />
                                    <span>
                                      {headerCopy.createMenu.newFunction}
                                    </span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createFunctions}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-function')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/functions/create',
                                  params: { projectId },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <Zap className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newFunction}</span>
                            </DropdownMenuItem>
                          )}
                          {showSandboxes ? (
                            !canCreateSandboxFlag ? (
                              <Tooltip>
                                <TooltipTrigger asChild>
                                  <span className="block">
                                    <DropdownMenuItem
                                      disabled
                                      className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                    >
                                      <SandboxesIcon className="h-4 w-4" />
                                      <span>{headerCopy.createMenu.newSandbox}</span>
                                    </DropdownMenuItem>
                                  </span>
                                </TooltipTrigger>
                                <TooltipContent>
                                  <p>{headerCopy.permissions.createSandboxes}</p>
                                </TooltipContent>
                              </Tooltip>
                            ) : (
                              <DropdownMenuItem
                                {...analyticsAttrs('create-sandbox')}
                                onClick={() => {
                                  navigate({
                                    to: '/projects/$projectId/sandboxes',
                                    params: { projectId },
                                    search: { create: 'sandbox' },
                                  })
                                }}
                                className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                              >
                                <SandboxesIcon className="h-4 w-4" />
                                <span>{headerCopy.createMenu.newSandbox}</span>
                              </DropdownMenuItem>
                            )
                          ) : null}
                          {!canCreateTopicFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <MessageSquare className="h-4 w-4" />
                                    <span>
                                      {headerCopy.createMenu.newMessage}
                                    </span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createTopics}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-topic')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/messaging',
                                  params: { projectId },
                                  search: { create: 'topic' },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <MessageSquare className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newMessage}</span>
                            </DropdownMenuItem>
                          )}

                          {showVideos ? (
                            !canCreateVideoFlag ? (
                              <Tooltip>
                                <TooltipTrigger asChild>
                                  <span className="block">
                                    <DropdownMenuItem
                                      disabled
                                      className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                    >
                                      <VideosIcon className="h-4 w-4" />
                                      <span>{headerCopy.createMenu.newVideo}</span>
                                    </DropdownMenuItem>
                                  </span>
                                </TooltipTrigger>
                                <TooltipContent>
                                  <p>{headerCopy.permissions.createVideos}</p>
                                </TooltipContent>
                              </Tooltip>
                            ) : (
                              <DropdownMenuItem
                                {...analyticsAttrs('create-video')}
                                onClick={() => {
                                  navigate({
                                    to: '/projects/$projectId/videos',
                                    params: { projectId },
                                    search: { create: 'video' },
                                  })
                                }}
                                className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                              >
                                <VideosIcon className="h-4 w-4" />
                                <span>{headerCopy.createMenu.newVideo}</span>
                              </DropdownMenuItem>
                            )
                          ) : null}
                          <DropdownMenuSeparator />
                          <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                            {headerCopy.createMenu.deploySection}
                          </DropdownMenuLabel>
                          {!canCreateSiteFlag ? (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <span className="block">
                                  <DropdownMenuItem
                                    disabled
                                    className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                  >
                                    <Globe className="h-4 w-4" />
                                    <span>{headerCopy.createMenu.newSite}</span>
                                  </DropdownMenuItem>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                <p>{headerCopy.permissions.createSites}</p>
                              </TooltipContent>
                            </Tooltip>
                          ) : (
                            <DropdownMenuItem
                              {...analyticsAttrs('create-site')}
                              onClick={() => {
                                navigate({
                                  to: '/projects/$projectId/sites/create',
                                  params: { projectId },
                                })
                              }}
                              className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                            >
                              <Globe className="h-4 w-4" />
                              <span>{headerCopy.createMenu.newSite}</span>
                            </DropdownMenuItem>
                          )}

                          {showAnalytics || showMonitors ? (
                            <>
                              <DropdownMenuSeparator />
                              <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                                {headerCopy.createMenu.observeSection}
                              </DropdownMenuLabel>
                              {showAnalytics ? (
                                !canCreateAnalyticsPropertyFlag ? (
                                  <Tooltip>
                                    <TooltipTrigger asChild>
                                      <span className="block">
                                        <DropdownMenuItem
                                          disabled
                                          className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                        >
                                          <AnalyticsIcon className="h-4 w-4" />
                                          <span>{headerCopy.createMenu.newAnalyticsProperty}</span>
                                        </DropdownMenuItem>
                                      </span>
                                    </TooltipTrigger>
                                    <TooltipContent>
                                      <p>{headerCopy.permissions.createAnalyticsProperties}</p>
                                    </TooltipContent>
                                  </Tooltip>
                                ) : (
                                  <DropdownMenuItem
                                    {...analyticsAttrs('create-analytics-property')}
                                    onClick={() => {
                                      navigate({
                                        to: '/projects/$projectId/analytics/add',
                                        params: { projectId },
                                      })
                                    }}
                                    className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                                  >
                                    <AnalyticsIcon className="h-4 w-4" />
                                    <span>{headerCopy.createMenu.newAnalyticsProperty}</span>
                                  </DropdownMenuItem>
                                )
                              ) : null}
                              {showMonitors ? (
                                !canCreateMonitorFlag ? (
                                  <Tooltip>
                                    <TooltipTrigger asChild>
                                      <span className="block">
                                        <DropdownMenuItem
                                          disabled
                                          className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                        >
                                          <Gauge className="h-4 w-4" />
                                          <span>{headerCopy.createMenu.newMonitor}</span>
                                        </DropdownMenuItem>
                                      </span>
                                    </TooltipTrigger>
                                    <TooltipContent>
                                      <p>{headerCopy.permissions.createMonitors}</p>
                                    </TooltipContent>
                                  </Tooltip>
                                ) : (
                                  <DropdownMenuItem
                                    {...analyticsAttrs('create-monitor')}
                                    onClick={() => {
                                      navigate({
                                        to: '/projects/$projectId/monitors',
                                        params: { projectId },
                                        search: { create: 'monitor' },
                                      })
                                    }}
                                    className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                                  >
                                    <Gauge className="h-4 w-4" />
                                    <span>{headerCopy.createMenu.newMonitor}</span>
                                  </DropdownMenuItem>
                                )
                              ) : null}
                            </>
                          ) : null}

                          {isCloud || showReviews ? (
                            <>
                              <DropdownMenuSeparator />
                              <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                                {headerCopy.createMenu.protectSection}
                              </DropdownMenuLabel>
                              {!isCloud ? null : !canCreateFirewallRuleFlag ? (
                                <Tooltip>
                                  <TooltipTrigger asChild>
                                    <span className="block">
                                      <DropdownMenuItem
                                        disabled
                                        className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                      >
                                        <Shield className="h-4 w-4" />
                                        <span>
                                          {
                                            headerCopy.createMenu
                                              .newFirewallRule
                                          }
                                        </span>
                                      </DropdownMenuItem>
                                    </span>
                                  </TooltipTrigger>
                                  <TooltipContent>
                                    <p>
                                      {
                                        headerCopy.permissions
                                          .createFirewallRules
                                      }
                                    </p>
                                  </TooltipContent>
                                </Tooltip>
                              ) : (
                                <DropdownMenuItem
                                  {...analyticsAttrs('create-firewall-rule')}
                                  onClick={() => {
                                    navigate({
                                      to: '/projects/$projectId/firewall/create',
                                      params: { projectId },
                                    })
                                  }}
                                  className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                                >
                                  <Shield className="h-4 w-4" />
                                  <span>
                                    {headerCopy.createMenu.newFirewallRule}
                                  </span>
                                </DropdownMenuItem>
                              )}
                              {showReviews ? (
                                !canAddReviewRepositoryFlag ? (
                                  <Tooltip>
                                    <TooltipTrigger asChild>
                                      <span className="block">
                                        <DropdownMenuItem
                                          disabled
                                          className="flex cursor-default items-center gap-2 rounded px-2 py-1.5 text-[13px] text-muted-foreground"
                                        >
                                          <GitPullRequest className="h-4 w-4" />
                                          <span>{headerCopy.createMenu.reviewRepository}</span>
                                        </DropdownMenuItem>
                                      </span>
                                    </TooltipTrigger>
                                    <TooltipContent>
                                      <p>{headerCopy.permissions.addReviewRepositories}</p>
                                    </TooltipContent>
                                  </Tooltip>
                                ) : (
                                  <DropdownMenuItem
                                    {...analyticsAttrs('add-review-repository')}
                                    onClick={() => {
                                      navigate({
                                        to: '/projects/$projectId/reviews/repositories',
                                        params: { projectId },
                                      })
                                    }}
                                    className="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-[13px] text-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground"
                                  >
                                    <GitPullRequest className="h-4 w-4" />
                                    <span>{headerCopy.createMenu.reviewRepository}</span>
                                  </DropdownMenuItem>
                                )
                              ) : null}
                            </>
                          ) : null}
                        </>
                      )}
                    </DropdownMenuContent>
                  </DropdownMenu>
                </div>
              )}
            </>
          )}
        </div>

        {showMarketingLinks ? (
          // Always occupy the center grid track (even when the nav is visually
          // hidden below 1280px). A `hidden` nav alone would leave the grid and
          // drop the right actions into the middle column.
          <div className="min-w-0 justify-self-center">
            <nav
              className="hidden items-center justify-center gap-1 @[1280px]:flex"
              aria-label={headerCopy.marketingNav.websiteNavigation}
            >
              {marketingNavItems.map((item) =>
                isMarketingProductsNavItem(item) ? (
                  <MarketingProductsNavPopover
                    key={item.label}
                    isActive={item.href === activeMarketingNavHref}
                  />
                ) : isMarketingSolutionsNavItem(item) ? (
                  <MarketingSolutionsNavPopover
                    key={item.label}
                    isActive={item.href === activeMarketingNavHref}
                  />
                ) : (
                  <MarketingNavLink
                    key={item.label}
                    item={item}
                    isActive={item.href === activeMarketingNavHref}
                    showChangelogBadge={showChangelogBadge}
                    changelogAriaLabel={
                      headerCopy.marketingNav.changelogNewUpdatesAria
                    }
                  />
                ),
              )}
              <MarketingGitHubStarsLink />
            </nav>
          </div>
        ) : null}

        {showCenterSearch ? (
          <div className="pointer-events-none absolute left-1/2 hidden w-full max-w-[25rem] -translate-x-1/2 px-4 @[900px]:block">
            <button
              type="button"
              {...analyticsAttrs('command-center')}
              onClick={openCommandCenter}
              className="pointer-events-auto flex h-9 w-full cursor-pointer items-center gap-2 rounded-md border border-border bg-accent/50 px-3 text-[13px] text-muted-foreground transition-colors hover:border-border hover:bg-accent"
            >
              <Search className="h-3.5 w-3.5 shrink-0" />
              <span className="min-w-0 flex-1 truncate text-start">
                {resolvedCenterSearchPlaceholder}
              </span>
              {searchModKey ? (
                <span className="ms-auto flex shrink-0 items-center gap-1">
                  <span dir="ltr" className="flex items-center gap-1">
                    <kbd className="rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium text-foreground/85">
                      {searchModKey}
                    </kbd>
                    <kbd className="rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium text-foreground/85">
                      K
                    </kbd>
                  </span>
                </span>
              ) : null}
            </button>
          </div>
        ) : null}

        {/* Right: Actions */}
        <div
          className={cn(
            'flex min-w-0 shrink-0 items-center gap-1 @[640px]:gap-2',
            showMarketingLinks && 'justify-self-end',
          )}
        >
          {optionalAuthPending ? (
            <div
              data-marketing-header-auth=""
              className="flex h-9 items-center gap-1 @[640px]:gap-2"
              aria-hidden
            >
              <div className="h-9 w-[4.75rem] shrink-0 rounded-md @[640px]:w-[4.875rem]" />
              <div className="h-9 w-[4.875rem] shrink-0 rounded-md" />
            </div>
          ) : (
            <div
              data-marketing-header-auth=""
              className={cn(
                'flex min-w-0 items-center gap-1 @[640px]:gap-2',
                fadeInAccountCluster &&
                  'animate-gpu-fade-in-slow motion-reduce:animate-none',
              )}
            >
          {showGuestHeader ? (
            <>
              {showCenterSearch ? (
                <button
                  type="button"
                  {...analyticsAttrs('command-center')}
                  onClick={openCommandCenter}
                  className="flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[900px]:hidden"
                  aria-label={resolvedCenterSearchPlaceholder}
                >
                  <Search className="h-4 w-4" />
                </button>
              ) : null}
              <Button
                asChild
                variant="outline"
                size="sm"
                className="h-9 text-[13px]"
              >
                <Link
                  to="/sign-in"
                  search={authRedirect ? { redirect: authRedirect } : undefined}
                  {...analyticsAttrs('auth-sign-in')}
                >
                  {headerCopy.actions.signIn}
                </Link>
              </Button>
              <Button
                asChild
                size="sm"
                variant="brandCta"
                className="h-9 px-2 text-[13px] @[390px]:px-3"
              >
                <Link
                  to="/sign-up"
                  search={authRedirect ? { redirect: authRedirect } : undefined}
                  {...analyticsAttrs('auth-sign-up')}
                >
                  {headerCopy.actions.signUp}
                </Link>
              </Button>
            </>
          ) : (
            <>
              {/* Search - full pill in console; compact Search+kbd on marketing so
                  both auth states keep a true-centered nav without collisions. */}
              {showRightSearch ? (
                showMarketingLinks ? (
                  <>
                    <button
                      type="button"
                      {...analyticsAttrs('command-center')}
                      onClick={openCommandCenter}
                      className="hidden h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-md border border-border bg-accent/50 px-2.5 text-[13px] text-muted-foreground transition-colors hover:border-border hover:bg-accent @[700px]:flex"
                      aria-label={headerCopy.search.compactPlaceholder}
                    >
                      <Search className="h-3.5 w-3.5 shrink-0" />
                      {searchModKey ? (
                        <kbd
                          dir="ltr"
                          className="rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium text-foreground/85"
                        >
                          {searchModKey}K
                        </kbd>
                      ) : null}
                    </button>
                    <button
                      type="button"
                      {...analyticsAttrs('command-center')}
                      onClick={openCommandCenter}
                      className="flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[700px]:hidden"
                      aria-label={headerCopy.search.compactPlaceholder}
                    >
                      <Search className="h-4 w-4" />
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      type="button"
                      {...analyticsAttrs('command-center')}
                      onClick={openCommandCenter}
                      className="hidden h-9 shrink-0 cursor-pointer items-center gap-2 rounded-md border border-border bg-accent/50 px-3 text-[13px] text-muted-foreground transition-colors hover:border-border hover:bg-accent @[700px]:flex"
                    >
                      <Search className="h-3.5 w-3.5 shrink-0" />
                      <span className="hidden @[850px]:inline">
                        {headerCopy.search.compactPlaceholder}
                      </span>
                      {searchModKey ? (
                        <span className="ms-2 hidden shrink-0 @[850px]:inline">
                          <kbd
                            dir="ltr"
                            className="rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium text-foreground/85"
                          >
                            {searchModKey}K
                          </kbd>
                        </span>
                      ) : null}
                    </button>

                    <button
                      type="button"
                      {...analyticsAttrs('command-center')}
                      onClick={openCommandCenter}
                      className="flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[700px]:hidden"
                      aria-label={headerCopy.search.compactPlaceholder}
                    >
                      <Search className="h-4 w-4" />
                    </button>
                  </>
                )
              ) : showCenterSearch ? (
                <button
                  type="button"
                  {...analyticsAttrs('command-center')}
                  onClick={openCommandCenter}
                  className="flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[900px]:hidden"
                  aria-label={resolvedCenterSearchPlaceholder}
                >
                  <Search className="h-4 w-4" />
                </button>
              ) : null}

              {/* Docs / Feedback / Support - console tools; on marketing only at
                  very wide widths so they cannot crowd the centered Changelog / stars. */}
              {!preLaunch ? (
                <>
                  {!showMarketingLinks ? (
                    <div className="hidden shrink-0 @[800px]:flex">
                      <Tooltip>
                        <TooltipTrigger asChild>
                          {marketingNavLinksExternal ? (
                            <a
                              href={docsHref}
                              target="_blank"
                              rel="noopener noreferrer"
                              aria-label={headerCopy.actions.docs}
                              className={HEADER_ICON_LINK_CLASS}
                              {...analyticsAttrs('header-docs')}
                            >
                              <BookOpen className="h-4 w-4" />
                            </a>
                          ) : (
                            <Link
                              to="/docs"
                              aria-label={headerCopy.actions.docs}
                              className={HEADER_ICON_LINK_CLASS}
                              {...analyticsAttrs('header-docs')}
                            >
                              <BookOpen className="h-4 w-4" />
                            </Link>
                          )}
                        </TooltipTrigger>
                        <TooltipContent>
                          <p>{headerCopy.actions.docs}</p>
                        </TooltipContent>
                      </Tooltip>
                    </div>
                  ) : null}

                  <div
                    className={cn(
                      'hidden shrink-0',
                      showMarketingLinks ? '@[1720px]:flex' : '@[900px]:flex',
                    )}
                  >
                    <Suspense fallback={HEADER_ICON_PLACEHOLDER}>
                      <SupportPopoverLazy orgId={orgId} />
                    </Suspense>
                  </div>
                </>
              ) : null}

              {showExperiments ? (
                <div className="flex shrink-0">
                  <Suspense fallback={HEADER_ICON_PLACEHOLDER}>
                    <ExperimentsPopoverLazy />
                  </Suspense>
                </div>
              ) : null}

              {/* Appwrite Beep: a phone that buzzes beside Notifications, for three weeks */}
              {showNotifications ? <BeepHeaderPromo /> : null}

              {/* Notifications - gated by the notifications profile feature */}
              {showNotifications && (
                <div className="flex shrink-0">
                  <Suspense fallback={HEADER_ICON_PLACEHOLDER}>
                    <NotificationCenterPopoverLazy />
                  </Suspense>
                </div>
              )}

              {/* Help/Agent - hidden on small containers; gated by the agent profile feature */}
              {showAgent && (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      aria-label={headerCopy.actions.assistant}
                      onClick={(event) => {
                        // Safari can leave the trigger focused after a tooltip
                        // open, which makes the next click feel like a no-op.
                        event.currentTarget.blur()
                        toggleChat()
                      }}
                      {...analyticsAttrs('ai-agent-open')}
                      className="hidden h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground @[1000px]:flex"
                    >
                      <BotMessageSquare className="h-4 w-4" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent>
                    <p className="flex items-center gap-1.5">
                      <span>{headerCopy.actions.assistant}</span>
                      <kbd className="pointer-events-none inline-flex items-center rounded bg-background/15 px-1.5 py-0.5 font-mono text-[10px] font-medium text-background">
                        <ShortcutGlyphs keys={agentToggleShortcutKeys} />
                      </kbd>
                    </p>
                  </TooltipContent>
                </Tooltip>
              )}

              {/* Divider before Upgrade Button - hidden on small containers */}
              {showHeaderUpgrade && (
                <div
                  className={cn(
                    'mx-1 hidden h-5 w-px shrink-0 bg-border @[640px]:mx-2',
                    showMarketingLinks ? '@[1720px]:block' : '@[850px]:block',
                  )}
                />
              )}

              {/* Upgrade Button - hidden on small containers; only when plan cost is 0 */}
              {showHeaderUpgrade && (
                <div
                  className={cn(
                    'hidden shrink-0 rounded-md focus-within:ring-2 focus-within:ring-ring focus-within:ring-offset-1 focus-within:ring-offset-background',
                    showMarketingLinks ? '@[1720px]:flex' : '@[850px]:flex',
                  )}
                >
                  <div className="upgrade-button-wrapper">
                    <Button
                      asChild
                      size="sm"
                      variant="brandCta"
                      className="h-9 shrink-0 cursor-pointer gap-1.5 px-3 text-[12px] font-semibold relative z-10 rounded-[calc(0.375rem-1px)]"
                    >
                      <Link
                        to="/upgrade"
                        search={{ orgId }}
                        {...analyticsAttrs('header-upgrade')}
                      >
                        <ArrowUpCircle className="h-4 w-4" />
                        {headerCopy.actions.upgrade}
                      </Link>
                    </Button>
                  </div>
                </div>
              )}

              {/* Divider - hidden on small containers and in pre-launch
                  (no neighboring console actions to separate from). */}
              {!preLaunch ? (
                <div
                  className={cn(
                    'mx-1 hidden h-5 w-px shrink-0 bg-border @[640px]:mx-2',
                    showMarketingLinks ? '@[1280px]:block' : '@[700px]:block',
                  )}
                />
              ) : null}

              {/* Console - `/` is the homepage for a signed-in visitor too, so
                  marketing pages keep the way into the Console in view. */}
              {showMarketingNav && !preLaunch ? (
                <Button
                  asChild
                  size="sm"
                  variant="brandCta"
                  className="h-9 shrink-0 px-2 text-[13px] @[390px]:px-3"
                >
                  <Link
                    {...(orgId
                      ? {
                          to: '/organizations/$orgId',
                          params: { orgId },
                        }
                      : { to: '/console' })}
                    {...analyticsAttrs('header-console-button')}
                  >
                    {headerCopy.actions.console}
                  </Link>
                </Button>
              ) : null}

              {/* User Menu */}
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <button
                    {...analyticsAttrs('user-menu')}
                    className="flex h-9 shrink-0 cursor-pointer items-center gap-2 rounded-md px-2 transition-colors hover:bg-accent min-w-0"
                  >
                    <Suspense
                      fallback={
                        <span className="h-6 w-6 shrink-0 rounded-full bg-muted" />
                      }
                    >
                      <PhotoAvatarLazy
                        userId={accountId}
                        name={displayName}
                        isCurrentUser
                        size="sm"
                        className="shrink-0"
                      />
                    </Suspense>
                    <div
                      className={cn(
                        'hidden min-w-0 text-start',
                        showMarketingLinks
                          ? '@[1600px]:block'
                          : '@[800px]:block',
                      )}
                    >
                      <p className="text-[13px] font-medium text-foreground truncate">
                        {displayName}
                      </p>
                    </div>
                    <ChevronDown
                      className={cn(
                        'hidden h-3.5 w-3.5 shrink-0 text-muted-foreground',
                        showMarketingLinks
                          ? '@[1600px]:block'
                          : '@[800px]:block',
                      )}
                    />
                  </button>
                </DropdownMenuTrigger>

                <DropdownMenuContent
                  align="end"
                  className="w-64 border-border bg-popover p-1"
                >
                  {/* Name and email open the account page. */}
                  {preLaunch ? (
                    <div className="px-3 py-3 text-start">
                      {accountIdentity}
                    </div>
                  ) : (
                    <DropdownMenuItem
                      asChild
                      className="flex-col items-stretch gap-0 px-3 py-2.5 text-start hover:bg-accent"
                    >
                      <Link
                        to="/account"
                        {...analyticsAttrs('account-menu-account')}
                      >
                        {accountIdentity}
                      </Link>
                    </DropdownMenuItem>
                  )}

                  <DropdownMenuSeparator className="my-1 bg-border" />

                  {/* Console pages already link the organization in the breadcrumb. */}
                  {showMarketingNav && (
                    <>
                      <DropdownMenuItem asChild>
                        <Link
                          {...(orgId
                            ? {
                                to: '/organizations/$orgId',
                                params: { orgId },
                              }
                            : { to: '/console' })}
                          className={ACCOUNT_MENU_ITEM_CLASS}
                          {...analyticsAttrs('header-console')}
                        >
                          <LayoutDashboard className="h-4 w-4" />
                          <span>{headerCopy.accountMenu.goToConsole}</span>
                        </Link>
                      </DropdownMenuItem>

                      <DropdownMenuSeparator className="my-1 bg-border" />
                    </>
                  )}

                  {/* Account Details */}
                  <div className="px-3 py-2 space-y-4 text-start">
                    {/* Member Since */}
                    {headerAccount?.registration && (
                      <div>
                        <p className="text-[11px] text-muted-foreground mb-1.5">
                          {headerCopy.accountMenu.memberSince}
                        </p>
                        <p className="text-[14px] text-foreground">
                          {memberSince}
                        </p>
                      </div>
                    )}

                    {/* Account ID */}
                    {accountId && (
                      <div>
                        <p className="text-[11px] text-muted-foreground mb-1.5">
                          {headerCopy.accountMenu.accountId}
                        </p>
                        <TooltipProvider delayDuration={0}>
                          <Tooltip>
                            <TooltipTrigger asChild>
                              <button
                                onClick={() =>
                                  copyToClipboard(accountId, 'accountId')
                                }
                                className="flex cursor-pointer items-center gap-1.5 group"
                              >
                                <p className="text-[14px] text-foreground font-mono">
                                  {accountId}
                                </p>
                                {copiedField === 'accountId' ? (
                                  <Check className="h-3.5 w-3.5 text-emerald-500" />
                                ) : (
                                  <Copy className="h-3.5 w-3.5 text-muted-foreground opacity-0 group-hover:opacity-100 transition-opacity" />
                                )}
                              </button>
                            </TooltipTrigger>
                            <TooltipContent side="left">
                              <p>
                                {copiedField === 'accountId'
                                  ? headerCopy.accountMenu.copied
                                  : headerCopy.accountMenu.copyAccountId}
                              </p>
                            </TooltipContent>
                          </Tooltip>
                        </TooltipProvider>
                      </div>
                    )}
                  </div>

                  {/* Every Free organization has this one, in either variant
                      of the upgrade experiment: it stays reachable when the
                      header button is hidden, by the test or a narrow screen. */}
                  {showUpgradeButton && (
                    <div className="px-2 pb-2 pt-1">
                      <DropdownMenuItem
                        asChild
                        className={cn(
                          buttonVariants({ variant: 'brandCta' }),
                          'h-9 w-full text-[13px] font-semibold hover:opacity-90 focus:bg-[var(--brand-cta)] focus:text-[var(--brand-cta-foreground)]',
                        )}
                      >
                        <Link
                          to="/upgrade"
                          search={{ orgId }}
                          {...analyticsAttrs('account-menu-upgrade')}
                        >
                          <ArrowUpCircle className="h-4 w-4 text-current" />
                          <span>{headerCopy.actions.upgrade}</span>
                        </Link>
                      </DropdownMenuItem>
                    </div>
                  )}

                  {preLaunch ? null : (
                    <>
                      <DropdownMenuSeparator className="my-1 bg-border" />

                      {accountMenuLinks.includes('home') && (
                        <DropdownMenuItem asChild>
                          {marketingNavLinksExternal ? (
                            <a
                              href={homeHref}
                              target="_blank"
                              rel="noopener noreferrer"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...analyticsAttrs('header-home')}
                            >
                              <Home className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.home}</span>
                            </a>
                          ) : (
                            <Link
                              to="/home"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...analyticsAttrs('header-home')}
                            >
                              <Home className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.home}</span>
                            </Link>
                          )}
                        </DropdownMenuItem>
                      )}

                      {accountMenuLinks.includes('docs') && (
                        <DropdownMenuItem asChild>
                          {marketingNavLinksExternal ? (
                            <a
                              href={docsHref}
                              target="_blank"
                              rel="noopener noreferrer"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...analyticsAttrs('header-docs')}
                            >
                              <BookOpen className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.docs}</span>
                            </a>
                          ) : (
                            <Link
                              to="/docs"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...analyticsAttrs('header-docs')}
                            >
                              <BookOpen className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.docs}</span>
                            </Link>
                          )}
                        </DropdownMenuItem>
                      )}

                      {accountMenuLinks.includes('changelog') && (
                        <DropdownMenuItem asChild>
                          {marketingNavLinksExternal ? (
                            <a
                              href={changelogHref}
                              target="_blank"
                              rel="noopener noreferrer"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...(showChangelogBadge
                                ? {
                                    'aria-label':
                                      headerCopy.marketingNav
                                        .changelogNewUpdatesAria,
                                  }
                                : {})}
                            >
                              <Clock className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.changelog}</span>
                            </a>
                          ) : (
                            <Link
                              to="/changelog"
                              className={ACCOUNT_MENU_ITEM_CLASS}
                              {...(showChangelogBadge
                                ? {
                                    'aria-label':
                                      headerCopy.marketingNav
                                        .changelogNewUpdatesAria,
                                  }
                                : {})}
                            >
                              <Clock className="h-4 w-4" />
                              <span>{headerCopy.accountMenu.changelog}</span>
                            </Link>
                          )}
                        </DropdownMenuItem>
                      )}

                      <DropdownMenuItem
                        className={ACCOUNT_MENU_ITEM_CLASS}
                        onSelect={() => {
                          window.setTimeout(() => {
                            setFeedbackDialogOpen(true)
                          }, 0)
                        }}
                        {...analyticsAttrs('account-menu-feedback')}
                      >
                        <MessageSquarePlus className="h-4 w-4" />
                        <span>{t('Feedback')}</span>
                      </DropdownMenuItem>
                    </>
                  )}

                  {showAdminSection && !preLaunch && (
                    <>
                      <DropdownMenuSeparator className="my-1 bg-border" />

                      <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                        {headerCopy.accountMenu.admin}
                      </DropdownMenuLabel>

                      <DropdownMenuItem asChild>
                        <Link to="/admin" className={ACCOUNT_MENU_ITEM_CLASS}>
                          <PanelsTopLeft className="h-4 w-4" />
                          <span>{headerCopy.accountMenu.dashboard}</span>
                        </Link>
                      </DropdownMenuItem>

                      <DropdownMenuItem
                        className={ACCOUNT_MENU_ITEM_CLASS}
                        onSelect={() => {
                          window.setTimeout(() => {
                            setImpersonateDialogOpen(true)
                          }, 0)
                        }}
                      >
                        <Eye className="h-4 w-4" />
                        <span>{headerCopy.accountMenu.impersonate}</span>
                      </DropdownMenuItem>

                      <DropdownMenuItem
                        className={ACCOUNT_MENU_ITEM_CLASS}
                        onSelect={() => {
                          window.setTimeout(() => {
                            setSwitchAccountDialogOpen(true)
                          }, 0)
                        }}
                      >
                        <Users className="h-4 w-4" />
                        <span>{t('Switch account')}</span>
                      </DropdownMenuItem>
                    </>
                  )}

                  <DropdownMenuSeparator className="my-1 bg-border" />

                  <ThemeToggle />

                  {holidayBannerIds.length > 0 && (
                    <DropdownMenuItem
                      onClick={hideHolidayDecorations}
                      className={ACCOUNT_MENU_ITEM_CLASS}
                    >
                      <EyeOff className="h-4 w-4" />
                      <span>{headerCopy.accountMenu.hideHolidayDecorations}</span>
                    </DropdownMenuItem>
                  )}

                  <DropdownMenuSeparator className="my-1 bg-border" />

                  <DropdownMenuItem
                    onClick={() => signOut()}
                    className={ACCOUNT_MENU_ITEM_CLASS}
                  >
                    <LogOut className="h-4 w-4" />
                    <span>{headerCopy.actions.signOut}</span>
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
              {impersonateDialogOpen ? (
                <Suspense fallback={null}>
                  <ImpersonateConsoleUserDialogLazy
                    open={impersonateDialogOpen}
                    onOpenChange={setImpersonateDialogOpen}
                  />
                </Suspense>
              ) : null}
              {switchAccountDialogOpen ? (
                <Suspense fallback={null}>
                  <ConsoleAccountSwitcherDialogLazy
                    open={switchAccountDialogOpen}
                    onOpenChange={setSwitchAccountDialogOpen}
                  />
                </Suspense>
              ) : null}
              {feedbackDialogOpen ? (
                <Suspense fallback={null}>
                  <FeedbackDialogLazy
                    open={feedbackDialogOpen}
                    onOpenChange={setFeedbackDialogOpen}
                    source="navbar"
                    orgId={orgId}
                    projectId={projectId ?? ''}
                  />
                </Suspense>
              ) : null}
            </>
          )}
            </div>
          )}
        </div>
      </header>
      {needsConsoleHeaderData ? (
        <Suspense fallback={null}>
          <ConsoleHeaderDataBridge
            projectId={projectId}
            orgIdFromRoute={orgIdFromRoute}
            preferredOrgId={preferredOrgId}
            shouldValidateBackOrganizationLink={
              shouldValidateBackOrganizationLink
            }
            onSnapshot={setConsoleHeaderData}
          />
        </Suspense>
      ) : null}
      {halloween ? (
        <Suspense fallback={null}>
          <HalloweenCobwebsLazy />
        </Suspense>
      ) : null}
      {christmas ? (
        <Suspense fallback={null}>
          {/* Rewind draws a 3D scene; twinkling would repaint the page over it. */}
          <ChristmasLightsLazy isStill={location.pathname === '/rewind'} />
        </Suspense>
      ) : null}
      {hanukkah ? (
        <Suspense fallback={null}>
          <HanukkahOrnamentsLazy />
        </Suspense>
      ) : null}
      {fourthOfJuly ? (
        <Suspense fallback={null}>
          <FourthOfJulyBuntingLazy />
        </Suspense>
      ) : null}
    </div>
  )
}

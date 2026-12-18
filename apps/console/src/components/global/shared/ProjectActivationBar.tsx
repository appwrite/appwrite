import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentProps,
  type ReactNode,
} from 'react'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, CodeXml, X } from 'lucide-react'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { McpIcon } from '@/components/global/shared/McpIcon'
import { useProjectConnectDialog } from '@/components/pages/projects/$projectId/shared/project-connect-dialog-context'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { trackEvent } from '@/lib/analytics'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { isFullscreenWizardPath } from '@/lib/console-banners/init-recap-promo-path'
import { canShowGetStartedSection } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { hasAccountMcpAgentConnected } from '@/lib/mcp-adoption'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import {
  formatCredits,
  getOnboardingRewardCredits,
  ONBOARDING_ACTIVATION_REWARD_CREDITS,
  useOnboardingCreditsVariant,
} from '@/lib/onboarding/rewards'
import type { ConsoleAccountCache } from '@/lib/react-query/hooks/auth'
import { useActivationRewards } from '@/lib/react-query/hooks/onboarding-flow'
import {
  buildProjectFirstPrompt,
  getProjectActivationSource,
  getProjectAgeBucket,
  isProjectActivated,
  isProjectActivationSnoozed,
  projectPingRealtimeEvent,
  snoozeProjectActivation,
  type ProjectActivationSource,
} from '@/lib/project-activation'
import {
  projectQueryOptions,
  useOrganizationScopes,
} from '@/lib/react-query/hooks'
import { accountConsentsQueryOptions } from '@/lib/react-query/hooks/account-applications'
import { registerConsoleRealtimeListener } from '@/lib/realtime/console-hub'
import { PROJECT_CHANNELS } from '@/lib/realtime/constants'
import { parseOnboardingPrefs, type UserPrefs } from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'

/**
 * Poll fast while someone is likely wiring the project up, slowly otherwise.
 * Realtime catches an SDK's first `client.ping()` before either.
 */
const FAST_POLL_MS = 5_000
const IDLE_POLL_MS = 30_000
const FAST_POLL_WINDOW_MS = 20 * 60 * 1000
/** While the Connect dialog is open, check often for a newly connected agent. */
const CONSENTS_POLL_MS = 5_000

/** Which of the bar's buttons was used last, for `Project Activated`. */
type ActivationCta = 'sdk' | 'mcp' | 'prompt'

const SOURCE_DETAIL: Record<ProjectActivationSource, string> = {
  sdk: 'Your app reached Appwrite through the SDK.',
  mcp: 'Your coding agent reached Appwrite through MCP.',
  request: 'Your project is live.',
}

/**
 * Project-wide bar for projects that have never received an API request.
 *
 * Sits in the layout's header banner stack (in the page flow, not a modal or
 * a floating card) on every project page until the first non-Console request
 * lands. Two ways in: Connect with an SDK (the Connect dialog's SDK tab) and
 * Connect with MCP (its MCP tab, or, once the account has an agent connected,
 * the onboarding flow's first prompt on the clipboard). It listens for the
 * first request and turns green the moment it arrives. Cloud only:
 * `firstAccessedAt` is set by Cloud.
 */
export function ProjectActivationBar({
  projectId,
  suppressed = false,
}: {
  projectId: string
  /** Hide while a billing alert, curtain or other blocking state is up. */
  suppressed?: boolean
}) {
  const t = useT()
  // The page on screen, not the one loading: hiding for a wizard before it
  // shows moved the whole page up for a moment.
  const pathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { account } = useAuth()
  const { features, isCloud } = useConsoleProfile()
  const { isScreenshotModeActive } = useScreenshotMode()
  const connectDialog = useProjectConnectDialog()

  const fastPollUntilRef = useRef(0)
  const lastCtaRef = useRef<ActivationCta | null>(null)
  const [snoozed, setSnoozed] = useState(() =>
    isProjectActivationSnoozed(projectId),
  )
  const [copied, setCopied] = useState(false)
  const [activatedVia, setActivatedVia] =
    useState<ProjectActivationSource | null>(null)
  const [successDismissed, setSuccessDismissed] = useState(false)
  const sawInactiveRef = useRef(false)
  const reportedRef = useRef(false)
  const shownReportedRef = useRef(false)
  const sawMcpDisconnectedRef = useRef(false)
  const mcpReportedRef = useRef(false)

  // The layout keeps this mounted across project switches.
  useEffect(() => {
    setSnoozed(isProjectActivationSnoozed(projectId))
    setActivatedVia(null)
    setSuccessDismissed(false)
    lastCtaRef.current = null
    fastPollUntilRef.current = 0
    sawInactiveRef.current = false
    reportedRef.current = false
    shownReportedRef.current = false
    sawMcpDisconnectedRef.current = false
    mcpReportedRef.current = false
  }, [projectId])

  // Peek at the cache first so a project that is already live never starts
  // polling; the layout loader has fetched it before this mounts.
  const cachedProject = queryClient.getQueryData(
    projectQueryOptions(projectId).queryKey,
  )
  const projectSeenLive = isProjectActivated(cachedProject)
  const { access, isLoading: scopesLoading } = useOrganizationScopes(
    cachedProject?.teamId,
  )

  const eligible =
    isCloud &&
    !suppressed &&
    !isScreenshotModeActive &&
    !!cachedProject &&
    cachedProject.status !== 'paused' &&
    !isFullscreenWizardPath(pathname) &&
    !scopesLoading &&
    canShowGetStartedSection(access, features)

  const watching = eligible && !projectSeenLive && !snoozed

  // Second observer on the shared project query: same cache entry the layout
  // reads, so `firstAccessedAt` updates everywhere at once.
  const { data: project } = useQuery({
    ...projectQueryOptions(projectId),
    refetchInterval: () =>
      watching
        ? Date.now() < fastPollUntilRef.current
          ? FAST_POLL_MS
          : IDLE_POLL_MS
        : false,
    refetchIntervalInBackground: false,
  })
  const latestProject = project ?? cachedProject
  const live = isProjectActivated(latestProject)

  // Has a coding agent signed in to Appwrite MCP? Same cache as the sidebar's
  // MCP dot. Checked again on focus and, while the Connect dialog is open,
  // every few seconds, so the button turns into the prompt once it connects.
  const dialogOpen = connectDialog?.isOpen ?? false
  const consentsQuery = useQuery({
    ...accountConsentsQueryOptions(),
    enabled: watching && features.agents,
    refetchOnWindowFocus: true,
    refetchInterval: (query) =>
      dialogOpen && !hasAccountMcpAgentConnected(query.state.data)
        ? CONSENTS_POLL_MS
        : false,
  })
  const mcpConnected =
    features.agents && hasAccountMcpAgentConnected(consentsQuery.data)
  // Without the consents API there is nothing to wait for.
  const mcpKnown = !features.agents || consentsQuery.isFetched

  // An SDK's first `client.ping()` also arrives over realtime: flip without
  // waiting for the next poll, then refresh the project so `firstAccessedAt`
  // is cached. Kept on while the bar is hidden (the Add app wizard sends the
  // same ping), so coming back from the wizard already shows the project live.
  const listening = isCloud && !!cachedProject && !projectSeenLive
  useEffect(() => {
    if (!listening) return
    let cancelled = false
    let unregister: (() => Promise<void>) | null = null
    const event = projectPingRealtimeEvent(projectId)
    void registerConsoleRealtimeListener([...PROJECT_CHANNELS], (response) => {
      if (cancelled || !(response.events ?? []).includes(event)) return
      setActivatedVia((current) => current ?? 'sdk')
      void queryClient.invalidateQueries({
        queryKey: projectQueryOptions(projectId).queryKey,
      })
    }).then((dispose) => {
      if (cancelled) void dispose()
      else unregister = dispose
    })
    return () => {
      cancelled = true
      if (unregister) void unregister()
    }
  }, [listening, projectId, queryClient])

  // Only celebrate a transition this session watched happen.
  useEffect(() => {
    if (!latestProject || !isCloud) return
    if (!live) {
      sawInactiveRef.current = true
      return
    }
    if (sawInactiveRef.current) {
      const source = getProjectActivationSource(latestProject) ?? 'request'
      setActivatedVia((current) => current ?? source)
    }
  }, [latestProject, isCloud, live])

  useEffect(() => {
    if (!activatedVia || reportedRef.current) return
    reportedRef.current = true
    trackEvent('Project Activated', {
      via: activatedVia,
      cta: lastCtaRef.current ?? 'none',
    })
  }, [activatedVia])

  // The waiting bar is on screen: once per project per page load, after the
  // MCP status is known so `mcpConnected` says which MCP button they saw.
  const waitingShown = watching && !live && !activatedVia
  const createdAt = cachedProject?.$createdAt
  useEffect(() => {
    if (!waitingShown || !mcpKnown || !createdAt) return
    if (shownReportedRef.current) return
    shownReportedRef.current = true
    trackEvent('Project Activation Bar Shown', {
      age: getProjectAgeBucket(createdAt),
      mcpConnected,
    })
  }, [createdAt, mcpConnected, mcpKnown, waitingShown])

  // A coding agent signed in to Appwrite MCP while the bar was up.
  useEffect(() => {
    if (!waitingShown || !mcpKnown) return
    if (!mcpConnected) {
      sawMcpDisconnectedRef.current = true
      return
    }
    if (!sawMcpDisconnectedRef.current || mcpReportedRef.current) return
    mcpReportedRef.current = true
    trackEvent('Project Activation MCP Connected', {
      cta: lastCtaRef.current ?? 'none',
    })
  }, [mcpConnected, mcpKnown, waitingShown])

  // Accounts offered activation credits in the onboarding earn them here
  // too, when the first request or the agent arrives after the flow closed.
  const creditsAccount =
    account && typeof account === 'object' && '$createdAt' in account
      ? (account as { $id: string; $createdAt: string })
      : null
  const creditsVariant = useOnboardingCreditsVariant(creditsAccount)
  const rewards = useActivationRewards({
    account: account as ConsoleAccountCache | undefined,
    orgId:
      isCloud && creditsVariant === 'activation'
        ? (cachedProject?.teamId ?? null)
        : null,
    projectId,
    simulation: null,
    poll: false,
    onClaimed: (reward) => {
      const credits = getOnboardingRewardCredits(reward)
      trackEvent(ONBOARDING_EVENTS.creditsClaimed, {
        reward,
        credits,
        step: 'project',
      })
      toast.success(
        t('{amount} in credits added to your organization.').replace(
          '{amount}',
          formatCredits(credits),
        ),
      )
    },
  })
  const requestCreditsOffered =
    rewards.eligible && !rewards.claimed.includes('api')

  // `useAuth` types the account loosely; only a signed-in user has prefs.
  const accountPrefs =
    account && typeof account === 'object' && 'prefs' in account
      ? (account.prefs as UserPrefs | undefined)
      : undefined
  const building = useMemo(
    () => parseOnboardingPrefs(accountPrefs).building,
    [accountPrefs],
  )
  const firstPrompt = useMemo(
    () =>
      buildProjectFirstPrompt({
        projectName: cachedProject?.name || t('My first project'),
        building,
        analytics: features.analytics,
        translate: t,
      }),
    [building, cachedProject?.name, features.analytics, t],
  )

  if (!eligible) return null

  if (activatedVia) {
    if (successDismissed) return null
    return (
      <div
        role="status"
        className="flex min-h-13 min-w-0 items-center gap-3 border-b border-emerald-600/15 bg-emerald-500/10 px-4 py-2.5 text-emerald-700 dark:border-emerald-400/20 dark:bg-emerald-500/15 dark:text-emerald-400"
      >
        <span
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-emerald-500/30 bg-emerald-500/10"
          aria-hidden
        >
          <Check className="h-3 w-3" />
        </span>
        <p className="min-w-0 flex-1 text-[13px] leading-snug">
          <span className="font-semibold">{t('First request received.')}</span>{' '}
          {t(SOURCE_DETAIL[activatedVia])}
        </p>
        <button
          type="button"
          onClick={() => setSuccessDismissed(true)}
          className="flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-md transition-colors hover:bg-emerald-500/15 [&_svg]:pointer-events-none"
          aria-label={t('Dismiss')}
          {...analyticsAttrs('project-activation-dismiss')}
        >
          <X className="h-4 w-4" aria-hidden />
        </button>
      </div>
    )
  }

  if (live || snoozed) return null

  // Someone is connecting now: check for the first request every few seconds.
  const startFastPoll = (cta: ActivationCta) => {
    lastCtaRef.current = cta
    fastPollUntilRef.current = Date.now() + FAST_POLL_WINDOW_MS
    void queryClient.invalidateQueries({
      queryKey: projectQueryOptions(projectId).queryKey,
    })
  }

  const handleSdk = () => {
    startFastPoll('sdk')
    if (connectDialog) {
      connectDialog.openConnect('app')
      return
    }
    void navigate({
      to: '/projects/$projectId/apps/add',
      params: { projectId },
    })
  }

  const handleMcp = async () => {
    if (!mcpConnected) {
      startFastPoll('mcp')
      if (connectDialog) {
        connectDialog.openConnect('mcp')
        return
      }
      void navigate({
        to: '/projects/$projectId/agents',
        params: { projectId },
        search: { agent: undefined },
      })
      return
    }
    try {
      await navigator.clipboard.writeText(firstPrompt)
    } catch {
      trackEvent('Project Activation Prompt Copy Failed')
      toast.error(t('Failed to copy prompt'))
      return
    }
    startFastPoll('prompt')
    setCopied(true)
    window.setTimeout(() => setCopied(false), 2000)
    toast.success(t('Prompt copied. Paste it into your coding agent.'))
  }

  const handleSnooze = () => {
    snoozeProjectActivation(projectId)
    setSnoozed(true)
  }

  const mcpButton = (
    <ActivationButton
      onClick={() => void handleMcp()}
      icon={
        copied ? (
          <Check className="h-3.5 w-3.5" aria-hidden />
        ) : (
          <span className="relative inline-flex">
            <McpIcon className="h-3.5 w-3.5" />
            {mcpConnected ? (
              <span
                className="absolute -end-0.5 -bottom-0.5 h-1.5 w-1.5 rounded-full bg-emerald-500 ring-2 ring-white dark:ring-zinc-900"
                aria-hidden
              />
            ) : null}
          </span>
        )
      }
      label={mcpConnected ? t('Copy MCP prompt') : t('Connect with MCP')}
      {...analyticsAttrs(
        mcpConnected
          ? 'project-activation-copy-mcp-prompt'
          : 'project-activation-connect-mcp',
      )}
    />
  )

  return (
    <div
      role="region"
      aria-label={t('Project activation')}
      className="relative flex min-h-13 min-w-0 flex-col gap-2.5 border-b border-amber-700/14 bg-amber-500/10 px-4 py-2.5 text-amber-700 dark:border-amber-400/22 dark:bg-amber-500/20 dark:text-amber-400 sm:flex-row sm:items-center sm:gap-4"
    >
      {/* Below `sm` the X sits beside the text, so both buttons share a row. */}
      <div className="flex min-w-0 flex-1 items-center gap-3 pe-8 sm:pe-0">
        <span className="relative flex h-2.5 w-2.5 shrink-0" aria-hidden>
          <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-amber-500 opacity-60 motion-reduce:animate-none" />
          <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-amber-500" />
        </span>
        <p className="min-w-0 text-[13px] leading-snug">
          <span className="font-semibold">
            {t('Waiting for your first request.')}
          </span>{' '}
          <span className="text-amber-700/75 dark:text-amber-400/75">
            {requestCreditsOffered ? (
              t('{amount} in credits pending.').replace(
                '{amount}',
                formatCredits(ONBOARDING_ACTIVATION_REWARD_CREDITS),
              )
            ) : (
              <>
                {t('Project created')}{' '}
                <DateTooltip
                  date={cachedProject.$createdAt}
                  live
                  className="text-amber-700/75 dark:text-amber-400/75"
                />
              </>
            )}
          </span>
        </p>
      </div>

      <div className="grid min-w-0 grid-cols-2 gap-2 sm:flex sm:items-center">
        <ActivationButton
          onClick={handleSdk}
          icon={<CodeXml className="h-3.5 w-3.5" aria-hidden />}
          label={t('Connect with an SDK')}
          {...analyticsAttrs('project-activation-connect-sdk')}
        />
        {mcpConnected ? (
          <Tooltip delayDuration={300}>
            <TooltipTrigger asChild>{mcpButton}</TooltipTrigger>
            <TooltipContent side="bottom" className="max-w-64">
              <p>
                {t(
                  'Your agent is connected to Appwrite MCP. Paste this prompt into it to build your first app.',
                )}
              </p>
            </TooltipContent>
          </Tooltip>
        ) : (
          mcpButton
        )}
        <Tooltip delayDuration={0}>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={handleSnooze}
              className="absolute end-2 top-2 flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-md transition-colors hover:bg-amber-500/15 sm:static dark:hover:bg-amber-500/25 [&_svg]:pointer-events-none"
              aria-label={t('Hide for 24 hours')}
              {...analyticsAttrs('project-activation-snooze')}
            >
              <X className="h-4 w-4" aria-hidden />
            </button>
          </TooltipTrigger>
          <TooltipContent side="bottom">
            <p>{t('Hide for 24 hours')}</p>
          </TooltipContent>
        </Tooltip>
      </div>
    </div>
  )
}

/** A quiet surface button on the amber bar: two of equal weight, side by side. */
function ActivationButton({
  icon,
  label,
  className,
  ...props
}: {
  icon: ReactNode
  label: string
} & Omit<ComponentProps<'button'>, 'children'>) {
  return (
    <button
      type="button"
      className={cn(
        'inline-flex h-8 min-w-0 shrink-0 cursor-pointer items-center justify-center gap-1.5 whitespace-nowrap rounded-md border border-amber-700/15 bg-white/85 px-2 text-[12.5px] font-medium text-zinc-800 shadow-[0_1px_2px_rgba(120,53,15,0.06)] transition-colors sm:gap-2 sm:px-3 sm:text-[13px]',
        'hover:border-amber-700/25 hover:bg-white',
        'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-500/40',
        'dark:border-amber-400/20 dark:bg-zinc-900/70 dark:text-zinc-100 dark:shadow-none dark:hover:border-amber-400/35 dark:hover:bg-zinc-900',
        // Clicks land on the button, never an icon: the analytics tracker
        // only reads HTML elements.
        '[&_svg]:pointer-events-none [&_svg]:text-amber-700 dark:[&_svg]:text-amber-400',
        className,
      )}
      {...props}
    >
      {icon}
      {label}
    </button>
  )
}

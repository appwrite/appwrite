import { useEffect, useId, useMemo, useState, type ReactNode } from 'react'
import { ArrowUpRight, Check } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import type { ConsoleAccountCache } from '@/lib/react-query/hooks/auth'
import { useOnboardingRewards } from '@/lib/react-query/hooks/onboarding-flow'
import { cn } from '@/lib/utils'
import {
  ONBOARDING_COMMUNITY_ACTIONS,
  type OnboardingCommunityAction,
} from '@/lib/onboarding/options'
import {
  getEarnedOnboardingRewards,
  ONBOARDING_REWARD_CREDITS,
  ONBOARDING_REWARD_TOTAL,
  type OnboardingRewardId,
} from '@/lib/onboarding/rewards'
import type { OnboardingSimulation } from '@/lib/onboarding/simulation'
import { ONBOARDING_MONO_LABEL_CLASS, OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

const CARD_CLASS =
  'flex min-h-[136px] flex-col justify-between gap-4 rounded-xl border p-4 text-start transition-colors'

const DONE_CARD_CLASS =
  'border-emerald-500/30 bg-emerald-500/[0.05] dark:border-emerald-400/25 dark:bg-emerald-400/[0.06]'

function StatusChip({
  done,
  children,
}: {
  done: boolean
  children: ReactNode
}) {
  return (
    <span
      className={cn(
        'inline-flex w-fit items-center gap-1 rounded-md border px-1.5 py-1',
        ONBOARDING_MONO_LABEL_CLASS,
        done
          ? 'border-emerald-500/30 text-emerald-700 dark:border-emerald-400/30 dark:text-emerald-400'
          : 'border-border bg-muted/50 text-muted-foreground group-hover:text-foreground',
      )}
    >
      {children}
    </span>
  )
}

/** Solid envelope; lucide only draws outlines. */
function MailSolidIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden
      className={className}
    >
      <path d="M1.5 8.67v8.58a3 3 0 0 0 3 3h15a3 3 0 0 0 3-3V8.67l-8.93 5.49a3 3 0 0 1-3.14 0L1.5 8.67Z" />
      <path d="M22.5 6.91v-.16a3 3 0 0 0-3-3h-15a3 3 0 0 0-3 3v.16l9.71 5.98a1.5 1.5 0 0 0 1.58 0l9.71-5.98Z" />
    </svg>
  )
}

/** Two solid coins, the front one cut out of the back one, with a rim. */
function CoinsSolidIcon({ className }: { className?: string }) {
  const id = useId()
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden
      className={className}
    >
      <mask id={`${id}-back`}>
        <rect width="24" height="24" fill="white" />
        <circle cx="15" cy="15" r="8.5" fill="black" />
      </mask>
      <mask id={`${id}-front`}>
        <rect width="24" height="24" fill="white" />
        <circle
          cx="15"
          cy="15"
          r="4.25"
          fill="none"
          stroke="black"
          strokeWidth="1.5"
        />
      </mask>
      <circle cx="9" cy="9" r="7" mask={`url(#${id}-back)`} />
      <circle cx="15" cy="15" r="7" mask={`url(#${id}-front)`} />
    </svg>
  )
}

/**
 * Opens a community page in its own window, centered over the console, so the
 * flow stays in place behind it. False when the browser blocked it.
 */
function openInWindow(href: string): boolean {
  const width = Math.min(1200, window.screen.availWidth - 80)
  const height = Math.min(860, window.screen.availHeight - 80)
  const left = Math.round(window.screenX + (window.outerWidth - width) / 2)
  const top = Math.round(window.screenY + (window.outerHeight - height) / 2)
  const popup = window.open(
    '',
    '_blank',
    `popup,width=${width},height=${height},left=${left},top=${top}`,
  )
  if (!popup) return false
  // Same as rel="noopener": the page gets no handle back to the console.
  popup.opener = null
  popup.location.href = href
  return true
}

function formatCredits(amount: number) {
  return `$${amount}`
}

/** The card's credits: offered, or added to the organization. */
function CreditTag({ claimed }: { claimed: boolean }) {
  const t = useT()
  const amount = formatCredits(ONBOARDING_REWARD_CREDITS)
  return (
    <span
      className={cn(
        'shrink-0 whitespace-nowrap',
        ONBOARDING_MONO_LABEL_CLASS,
        claimed
          ? 'text-emerald-700 dark:text-emerald-400'
          : 'text-muted-foreground',
      )}
    >
      {(claimed ? t('{amount} credits added') : t('+{amount} credits')).replace(
        '{amount}',
        amount,
      )}
    </span>
  )
}

/** Icon with the card's credits, if it earns any, across from it, then the title. */
function CardTitle({
  icon,
  title,
  rewardId,
  rewards,
}: {
  icon: ReactNode
  title: string
  rewardId?: OnboardingRewardId
  rewards: { eligible: boolean; claimed: OnboardingRewardId[] }
}) {
  return (
    <div className="space-y-3">
      <div className="flex h-4 items-center justify-between gap-2">
        <span className="flex h-4 w-4 shrink-0 items-center justify-center text-muted-foreground">
          {icon}
        </span>
        {rewardId && rewards.eligible ? (
          <CreditTag claimed={rewards.claimed.includes(rewardId)} />
        ) : null}
      </div>
      <p className="truncate text-[14px] font-medium text-foreground">
        {title}
      </p>
    </div>
  )
}

/**
 * Step 1: onboarding, and ways to follow and support Appwrite. Every card opens
 * the community in its own window and is marked done when the person comes back;
 * nothing here blocks the flow.
 * Each completed card adds credits to the organization once.
 */
export function CommunityStep({
  frame,
  prefs,
  update,
  goNext,
  track,
  orgId,
  simulation,
}: OnboardingStepProps & {
  orgId: string | null
  simulation: OnboardingSimulation | null
}) {
  const t = useT()
  const { account } = useAuth()
  const earned = useMemo(
    () => getEarnedOnboardingRewards(prefs.community),
    [prefs.community],
  )
  const rewards = useOnboardingRewards({
    account: account as ConsoleAccountCache | undefined,
    orgId,
    earned,
    simulation,
    onClaimed: (reward) =>
      track(ONBOARDING_EVENTS.creditsClaimed, {
        reward,
        credits: ONBOARDING_REWARD_CREDITS,
      }),
  })

  // Cards opened in another tab, not yet done: they complete (and earn their
  // credits) once the person leaves for that tab and comes back to this one.
  const [opened, setOpened] = useState<OnboardingCommunityAction['id'][]>([])
  useEffect(() => {
    if (opened.length === 0) return
    let left = document.visibilityState === 'hidden' || !document.hasFocus()
    let settled = false
    const leave = () => {
      left = true
    }
    const back = () => {
      if (settled || !left || document.visibilityState !== 'visible') return
      settled = true
      const added = opened.filter((id) => !prefs.community.includes(id))
      if (added.length > 0) {
        update({ community: [...prefs.community, ...added] })
      }
      setOpened([])
    }
    const onVisibility = () => {
      if (document.visibilityState === 'hidden') leave()
      else back()
    }
    window.addEventListener('blur', leave)
    window.addEventListener('focus', back)
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      window.removeEventListener('blur', leave)
      window.removeEventListener('focus', back)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [opened, prefs.community, update])

  return (
    <OnboardingShell
      step="community"
      title={t('Welcome to Appwrite')}
      description={t(
        'Join the developers building with Appwrite: get help, follow launches, and help more people find us.',
      )}
      badge="optional"
      notice={frame.notice}
      primary={{ label: t('Continue'), onClick: () => goNext() }}
    >
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <div className={cn(CARD_CLASS, DONE_CARD_CLASS)}>
          <div className="space-y-1.5">
            <CardTitle
              icon={<MailSolidIcon className="h-4 w-4" />}
              title={t('Email verified')}
              rewards={rewards}
            />
            <p className="text-[12px] leading-snug text-muted-foreground">
              {t('Your account is ready to build on.')}
            </p>
          </div>
          <StatusChip done>
            <Check className="h-3 w-3" />
            {t('Verified')}
          </StatusChip>
        </div>

        {ONBOARDING_COMMUNITY_ACTIONS.map((action) => {
          const done = prefs.community.includes(action.id)
          const description = action.count
            ? t(action.description).replace('{count}', action.count)
            : t(action.description)
          return (
            <a
              key={action.id}
              href={action.href}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(event) => {
                // A plain click opens a window; modifier clicks keep the
                // browser's own tab handling, as does a blocked window.
                const plain =
                  event.button === 0 &&
                  !event.metaKey &&
                  !event.ctrlKey &&
                  !event.shiftKey &&
                  !event.altKey
                if (plain && openInWindow(action.href)) {
                  event.preventDefault()
                }
                if (!done && !opened.includes(action.id)) {
                  setOpened((current) => [...current, action.id])
                }
                track(ONBOARDING_EVENTS.communityOpened, { action: action.id })
              }}
              className={cn(
                'group outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
                CARD_CLASS,
                done
                  ? DONE_CARD_CLASS
                  : 'border-border bg-card/50 hover:bg-muted/40',
              )}
            >
              <div className="space-y-1.5">
                <CardTitle
                  icon={<action.icon className="h-4 w-4" />}
                  title={t(action.title)}
                  rewardId={action.id}
                  rewards={rewards}
                />
                <p className="text-[12px] leading-snug text-muted-foreground">
                  {description}
                </p>
              </div>
              <StatusChip done={done}>
                {done ? (
                  <>
                    <Check className="h-3 w-3" />
                    {t(action.done)}
                  </>
                ) : (
                  <>
                    {t(action.cta)}
                    <ArrowUpRight className="h-3 w-3 rtl:-scale-x-100" />
                  </>
                )}
              </StatusChip>
            </a>
          )
        })}
      </div>

      {rewards.eligible ? (
        <div className="mt-7 flex items-start gap-3 text-[12px] leading-relaxed text-muted-foreground">
          <CoinsSolidIcon className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <p>
            <span className="font-medium text-foreground">
              {(rewards.claimed.length === 0
                ? t('Earn {amount} in credits for each, up to {total}.')
                : t('{earned} of {total} in credits earned.')
              )
                .replace('{amount}', formatCredits(ONBOARDING_REWARD_CREDITS))
                .replace(
                  '{earned}',
                  formatCredits(
                    rewards.claimed.length * ONBOARDING_REWARD_CREDITS,
                  ),
                )
                .replace('{total}', formatCredits(ONBOARDING_REWARD_TOTAL))}
            </span>{' '}
            {t(
              'Credits are added to your organization and apply when you upgrade to Pro. They stay valid for 6 months.',
            )}
          </p>
        </div>
      ) : null}
    </OnboardingShell>
  )
}

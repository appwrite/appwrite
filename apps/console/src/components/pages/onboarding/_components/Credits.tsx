import { useId } from 'react'
import { Check } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import {
  formatCredits,
  getPendingActivationRewards,
  ONBOARDING_ACTIVATION_REWARD_CREDITS,
  ONBOARDING_ACTIVATION_REWARD_IDS,
  type OnboardingActivationRewardId,
  type OnboardingRewardId,
} from '@/lib/onboarding/rewards'
import { cn } from '@/lib/utils'
import { ONBOARDING_MONO_LABEL_CLASS } from './OnboardingShell'

/**
 * Activation credits the account is offered: what is claimed, and what the
 * account has done. `null` where the account is offered none.
 */
export type ActivationCredits = {
  claimed: OnboardingRewardId[]
  agentConnected: boolean
  requestReceived: boolean
}

/** Amber while credits wait on the person, green once they are added. */
const PENDING_CLASS =
  'border-amber-500/35 bg-amber-500/[0.08] text-amber-700 dark:border-amber-400/30 dark:bg-amber-400/[0.08] dark:text-amber-400'
const ADDED_CLASS =
  'border-emerald-500/30 bg-emerald-500/[0.06] text-emerald-700 dark:border-emerald-400/30 dark:bg-emerald-400/[0.06] dark:text-emerald-400'

/** Two solid coins, the front one cut out of the back one, with a rim. */
export function CoinsSolidIcon({ className }: { className?: string }) {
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

/** A reward's credits: offered, or added to the organization. */
export function CreditTag({
  amount,
  claimed,
}: {
  amount: number
  claimed: boolean
}) {
  const t = useT()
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
        formatCredits(amount),
      )}
    </span>
  )
}

/** Credits waiting on something the person does, or added once they did. */
export function PendingCreditTag({
  amount,
  claimed,
}: {
  amount: number
  claimed: boolean
}) {
  const t = useT()
  return (
    <span
      className={cn(
        'inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md border px-1.5 py-1',
        ONBOARDING_MONO_LABEL_CLASS,
        claimed ? ADDED_CLASS : PENDING_CLASS,
      )}
    >
      {claimed ? (
        <Check className="h-3 w-3" />
      ) : (
        <span className="h-1.5 w-1.5 rounded-full bg-current" />
      )}
      {(claimed ? t('{amount} added') : t('{amount} pending')).replace(
        '{amount}',
        formatCredits(amount),
      )}
    </span>
  )
}

/** How much is still pending, or that it was all added. */
function getCreditsHeadline(
  t: ReturnType<typeof useT>,
  credits: ActivationCredits,
) {
  const pending = getPendingActivationRewards(credits.claimed)
  return pending.length === 0
    ? t('{amount} in credits added').replace(
        '{amount}',
        formatCredits(
          ONBOARDING_ACTIVATION_REWARD_CREDITS *
            ONBOARDING_ACTIVATION_REWARD_IDS.length,
        ),
      )
    : t('{amount} in credits pending').replace(
        '{amount}',
        formatCredits(ONBOARDING_ACTIVATION_REWARD_CREDITS * pending.length),
      )
}

/** The onboarding header's reminder of the credits still pending. */
export function PendingCreditsChip({
  credits,
}: {
  credits: ActivationCredits
}) {
  const t = useT()
  const added = getPendingActivationRewards(credits.claimed).length === 0
  return (
    <span
      role="status"
      className={cn(
        'inline-flex items-center gap-1.5 rounded-md border px-2 py-1',
        ONBOARDING_MONO_LABEL_CLASS,
        added ? ADDED_CLASS : PENDING_CLASS,
      )}
    >
      <CoinsSolidIcon className="h-3 w-3" />
      {getCreditsHeadline(t, credits)}
    </span>
  )
}

const ACTIVATION_ROWS: {
  id: OnboardingActivationRewardId
  title: string
  detail: string
}[] = [
  {
    id: 'mcp',
    title: 'Connect your coding agent',
    detail: 'Sign in to Appwrite from your agent over MCP.',
  },
  {
    id: 'api',
    title: 'Make your first API request',
    detail: 'From your app with an SDK, or from your agent with a prompt.',
  },
]

/**
 * The activation credits as a checklist: what is pending, what each step
 * pays, and what is added.
 */
export function PendingCredits({
  credits,
  description,
  className,
}: {
  credits: ActivationCredits
  description: string
  className?: string
}) {
  const t = useT()
  const done =
    ONBOARDING_ACTIVATION_REWARD_IDS.length -
    getPendingActivationRewards(credits.claimed).length
  const added = done === ONBOARDING_ACTIVATION_REWARD_IDS.length

  return (
    <section
      aria-label={t('Credits')}
      className={cn(
        'overflow-hidden rounded-xl border',
        added
          ? 'border-emerald-500/30 dark:border-emerald-400/25'
          : 'border-amber-500/35 dark:border-amber-400/30',
        className,
      )}
    >
      <div
        className={cn(
          'flex items-start gap-3 px-4 py-3.5',
          added
            ? 'bg-emerald-500/[0.05] dark:bg-emerald-400/[0.06]'
            : 'bg-amber-500/[0.06] dark:bg-amber-400/[0.06]',
        )}
      >
        <CoinsSolidIcon
          className={cn(
            'mt-0.5 h-4 w-4 shrink-0',
            added
              ? 'text-emerald-600 dark:text-emerald-400'
              : 'text-amber-600 dark:text-amber-400',
          )}
        />
        <div className="min-w-0 flex-1 space-y-0.5">
          <p className="text-[14px] font-medium text-foreground" role="status">
            {getCreditsHeadline(t, credits)}
          </p>
          <p className="text-[12px] leading-relaxed text-muted-foreground">
            {added
              ? t('They are in your organization, ready for when you upgrade.')
              : description}
          </p>
        </div>
        <span
          className={cn(
            'shrink-0 pt-1 text-muted-foreground',
            ONBOARDING_MONO_LABEL_CLASS,
          )}
        >
          {t('{done} of {total} done')
            .replace('{done}', String(done))
            .replace(
              '{total}',
              String(ONBOARDING_ACTIVATION_REWARD_IDS.length),
            )}
        </span>
      </div>
      <ul className="divide-y divide-border border-t border-border">
        {ACTIVATION_ROWS.map((row) => {
          const claimed = credits.claimed.includes(row.id)
          return (
            <li key={row.id} className="flex items-center gap-3 px-4 py-3">
              {claimed ? (
                <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white dark:bg-emerald-500">
                  <Check className="h-3 w-3" strokeWidth={3} />
                </span>
              ) : (
                <span className="h-5 w-5 shrink-0 rounded-full border-[1.5px] border-dashed border-amber-500/80 dark:border-amber-400/70" />
              )}
              <span className="min-w-0 flex-1">
                <span
                  className={cn(
                    'block text-[13px] font-medium',
                    claimed ? 'text-muted-foreground' : 'text-foreground',
                  )}
                >
                  {t(row.title)}
                </span>
                <span className="block text-[12px] leading-snug text-muted-foreground">
                  {t(row.detail)}
                </span>
              </span>
              <PendingCreditTag
                amount={ONBOARDING_ACTIVATION_REWARD_CREDITS}
                claimed={claimed}
              />
            </li>
          )
        })}
      </ul>
      <p className="border-t border-border px-4 py-2.5 text-[12px] leading-relaxed text-muted-foreground">
        {t(
          'Credits are added to your organization and apply when you upgrade to Pro. They stay valid for 6 months.',
        )}
      </p>
    </section>
  )
}

/** What a step's credits pay for, then how credits work. */
export function CreditsNote({
  headline,
  className,
}: {
  headline: string
  className?: string
}) {
  const t = useT()
  return (
    <div
      className={cn(
        'flex items-start gap-3 text-[12px] leading-relaxed text-muted-foreground',
        className,
      )}
    >
      <CoinsSolidIcon className="mt-0.5 h-3.5 w-3.5 shrink-0" />
      <p>
        <span className="font-medium text-foreground">{headline}</span>{' '}
        {t(
          'Credits are added to your organization and apply when you upgrade to Pro. They stay valid for 6 months.',
        )}
      </p>
    </div>
  )
}

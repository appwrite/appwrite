import type { ReactNode } from 'react'
import { ArrowLeft } from 'lucide-react'
import { AppwriteLogo } from '@/components/global/auth/AppwriteLogo'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import {
  ONBOARDING_STEPS,
  getOnboardingStepIndex,
  type OnboardingStepId,
} from '@/lib/onboarding/flow'

/** Shared column width for the header, content, and footer. */
export const ONBOARDING_COLUMN_CLASS =
  'mx-auto w-full max-w-[760px] px-4 sm:px-6'

/** Small uppercase mono label (step counter, badges, card status). */
export const ONBOARDING_MONO_LABEL_CLASS =
  'font-mono text-[10px] font-medium uppercase tracking-[0.16em]'

export type OnboardingStepBadge = 'optional' | 'final'

export type OnboardingPrimaryAction = {
  label: string
  onClick: () => void
  disabled?: boolean
  /** Tooltip on the disabled button explaining what is missing. */
  disabledReason?: string
}

type OnboardingShellProps = {
  step: OnboardingStepId
  title: string
  description: string
  badge?: OnboardingStepBadge
  children: ReactNode
  primary?: OnboardingPrimaryAction
  onBack?: () => void
  onSkip?: () => void
  /** Pending work (creating a project): disables the footer. */
  busy?: boolean
  /** Shown above the title row while simulating from the debug menu. */
  notice?: ReactNode
}

function StepProgress({ step }: { step: OnboardingStepId }) {
  const current = getOnboardingStepIndex(step)
  return (
    <div className="flex items-center gap-1.5" aria-hidden>
      {ONBOARDING_STEPS.map((id, index) => (
        <span
          key={id}
          className={cn(
            'h-1.5 rounded-full transition-[width,background-color] duration-300',
            index === current
              ? 'w-8 bg-emerald-500 dark:bg-emerald-400'
              : index < current
                ? 'w-1.5 bg-foreground/35'
                : 'w-1.5 bg-foreground/12',
          )}
        />
      ))}
    </div>
  )
}

function StepBadge({ badge }: { badge: OnboardingStepBadge }) {
  const t = useT()
  return (
    <span
      className={cn(
        'shrink-0 rounded-md border px-2 py-1',
        ONBOARDING_MONO_LABEL_CLASS,
        badge === 'final'
          ? 'border-[color-mix(in_oklch,var(--brand-cta)_45%,transparent)] bg-[color-mix(in_oklch,var(--brand-cta)_6%,transparent)] text-[var(--brand-cta)]'
          : 'border-border bg-muted/60 text-muted-foreground',
      )}
    >
      {badge === 'final' ? t('Final step') : t('Optional')}
    </span>
  )
}

/**
 * Full-page frame for every onboarding step: brand header, title with an
 * optional or final badge, step progress, a scrolling body, and a footer
 * that stays in reach on small screens.
 */
export function OnboardingShell({
  step,
  title,
  description,
  badge,
  children,
  primary,
  onBack,
  onSkip,
  busy = false,
  notice,
}: OnboardingShellProps) {
  const t = useT()
  const stepNumber = getOnboardingStepIndex(step) + 1

  const primaryButton = primary ? (
    <Button
      type="button"
      variant="brandCta"
      className="h-9 min-w-28 px-5 text-[13px]"
      onClick={primary.onClick}
      disabled={busy || primary.disabled}
      data-analytics-track="manual"
    >
      {primary.label}
    </Button>
  ) : null

  return (
    <div
      className="flex h-[100dvh] max-h-[100dvh] w-full flex-col overflow-hidden bg-background text-foreground"
      data-analytics-track="manual"
    >
      <header className="shrink-0">
        <div
          className={cn(
            ONBOARDING_COLUMN_CLASS,
            'flex h-16 items-center justify-between gap-4',
          )}
        >
          <AppwriteLogo className="h-5 w-auto shrink-0" />
        </div>
        <div className={cn(ONBOARDING_COLUMN_CLASS, 'pt-6 sm:pt-10')}>
          {notice}
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0 space-y-1.5">
              <h1 className="text-[24px] font-semibold leading-tight tracking-tight sm:text-[30px]">
                {title}
              </h1>
              <p className="text-[13px] leading-relaxed text-muted-foreground">
                {description}
              </p>
            </div>
            {badge ? <StepBadge badge={badge} /> : null}
          </div>
          <div className="mt-6 flex items-center justify-between gap-4">
            <StepProgress step={step} />
            <span
              className={cn(
                'rounded-md bg-muted px-2 py-1 text-muted-foreground',
                ONBOARDING_MONO_LABEL_CLASS,
              )}
            >
              {t('Step {current} of {total}')
                .replace('{current}', String(stepNumber))
                .replace('{total}', String(ONBOARDING_STEPS.length))}
            </span>
          </div>
        </div>
      </header>

      <main className="overlay-scrollbar min-h-0 flex-1 overflow-y-auto">
        <div className={cn(ONBOARDING_COLUMN_CLASS, 'py-6')}>{children}</div>
      </main>

      <footer className="shrink-0">
        <div className={ONBOARDING_COLUMN_CLASS}>
          <div className="flex items-center justify-between gap-3 border-t border-border py-4">
            <div>
              {onBack ? (
                <Button
                  type="button"
                  variant="secondary"
                  className="h-9 gap-1.5 text-[13px]"
                  onClick={onBack}
                  disabled={busy}
                >
                  <ArrowLeft className="h-4 w-4 rtl:rotate-180" />
                  {t('Back')}
                </Button>
              ) : null}
            </div>
            <div className="flex items-center gap-2">
              {onSkip ? (
                <Button
                  type="button"
                  variant="outline"
                  className="h-9 text-[13px]"
                  onClick={onSkip}
                  disabled={busy}
                >
                  {t('Skip')}
                </Button>
              ) : null}
              {primaryButton && primary?.disabled && primary.disabledReason ? (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <span tabIndex={0}>{primaryButton}</span>
                  </TooltipTrigger>
                  <TooltipContent side="top">
                    {primary.disabledReason}
                  </TooltipContent>
                </Tooltip>
              ) : (
                primaryButton
              )}
            </div>
          </div>
        </div>
      </footer>
    </div>
  )
}

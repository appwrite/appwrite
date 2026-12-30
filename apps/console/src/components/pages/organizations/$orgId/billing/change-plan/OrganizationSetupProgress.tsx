import { Check, Loader2 } from '@/lib/icons'
import { cn } from '@/lib/utils'
import { translate, useT } from '@/lib/i18n/translate'
import type { DowngradeDeletionStep } from '@/lib/billing/downgrade-deletion-steps'

export type OrganizationSetupPhase =
  | 'submitting'
  | 'updating-plan'
  | 'deleting-projects'
  | 'deleting-resources'
  | 'deleting-memberships'
  | 'deleting-organization'
  | 'confirming-payment'
  | 'activating'
  | 'complete'

export type OrganizationSetupProgressState = {
  mode: 'create' | 'upgrade' | 'downgrade'
  /** The same plan paid the other way, which is no downgrade to people. */
  intervalSwitch?: boolean
  phase: OrganizationSetupPhase
  organizationName?: string
  planLabel: string
  showPaymentStep: boolean
  showActivationStep: boolean
  showPlanUpdateStep?: boolean
  showProjectDeletionStep?: boolean
  showResourceDeletionStep?: boolean
  showMembershipDeletionStep?: boolean
  showOrganizationDeletionStep?: boolean
  /** What the run deletes, with live status. Listed order, not run order. */
  deletionSummary?: (DowngradeDeletionStep & {
    status: 'pending' | 'running' | 'done'
  })[]
  deletedOrganizationName?: string
}

type SetupStep = {
  phase: OrganizationSetupPhase
  label: string
  description: string
}

function buildSteps(state: OrganizationSetupProgressState): SetupStep[] {
  const {
    mode,
    planLabel,
    showPaymentStep,
    showActivationStep,
    organizationName,
    showPlanUpdateStep,
    showProjectDeletionStep,
    showResourceDeletionStep,
    showMembershipDeletionStep,
    showOrganizationDeletionStep,
  } = state

  if (mode === 'downgrade') {
    const steps: SetupStep[] = []

    if (showResourceDeletionStep) {
      steps.push({
        phase: 'deleting-resources',
        label: 'Deleting resources',
        description: 'Removing the items you marked for deletion.',
      })
    }

    if (showOrganizationDeletionStep) {
      steps.push({
        phase: 'deleting-organization',
        label: 'Deleting organization',
        description: 'Removing the organization you chose not to keep.',
      })
    }

    if (showProjectDeletionStep) {
      steps.push({
        phase: 'deleting-projects',
        label: 'Deleting projects',
        description: 'Removing projects that are not kept for the target plan.',
      })
    }

    if (showPlanUpdateStep) {
      steps.push({
        phase: 'updating-plan',
        label: 'Updating plan',
        description: translate('Applying your {plan} plan changes.').replace('{plan}', planLabel),
      })
    }

    if (showMembershipDeletionStep) {
      steps.push({
        phase: 'deleting-memberships',
        label: 'Deleting members',
        description: 'Removing members that are not kept for the target plan.',
      })
    }

    steps.push({
      phase: 'complete',
      label: 'Finishing up',
      description: 'Preparing your organization dashboard.',
    })

    return steps
  }

  const steps: SetupStep[] = [
    {
      phase: 'submitting',
      label: mode === 'create' ? 'Creating organization' : 'Updating plan',
      description:
        mode === 'create'
          ? organizationName
            ? translate('Setting up {name} and your billing profile.').replace('{name}', organizationName)
            : 'Setting up your workspace and billing profile.'
          : translate('Applying your {plan} plan changes.').replace('{plan}', planLabel),
    },
  ]

  if (showProjectDeletionStep) {
    steps.push({
      phase: 'deleting-projects',
      label: 'Deleting projects',
      description: 'Removing projects that are not kept for the target plan.',
    })
  }

  if (showResourceDeletionStep) {
    steps.push({
      phase: 'deleting-resources',
      label: 'Deleting resources',
      description: 'Removing resources that are not kept for the target plan.',
    })
  }

  if (showOrganizationDeletionStep) {
    steps.push({
      phase: 'deleting-organization',
      label: 'Deleting organization',
      description: 'Removing the organization you chose not to keep.',
    })
  }

  if (showPaymentStep) {
    steps.push({
      phase: 'confirming-payment',
      label: 'Confirming payment',
      description: 'Securing your subscription with your payment method.',
    })
  }

  if (showActivationStep) {
    steps.push({
      phase: 'activating',
      label: 'Activating plan',
      description: translate('Enabling {plan} features for your organization.').replace('{plan}', planLabel),
    })
  }

  steps.push({
    phase: 'complete',
    label: 'Finishing up',
    description: 'Preparing your organization dashboard.',
  })

  return steps
}

function getPhaseIndex(steps: SetupStep[], phase: OrganizationSetupPhase): number {
  const index = steps.findIndex((step) => step.phase === phase)
  return index >= 0 ? index : 0
}

interface OrganizationSetupProgressProps {
  progress: OrganizationSetupProgressState
}

export function OrganizationSetupProgress({
  progress,
}: OrganizationSetupProgressProps) {
  const t = useT()
  const steps = buildSteps(progress)
  const activeIndex = getPhaseIndex(steps, progress.phase)
  const deletionSummary = progress.deletionSummary ?? []
  const showDeletionSummary =
    deletionSummary.length > 0 || !!progress.deletedOrganizationName
  const headline =
    progress.mode === 'create'
      ? t('Setting up your organization')
      : progress.mode === 'downgrade' && !progress.intervalSwitch
        ? t('Downgrading your plan')
      : t('Updating your plan')

  return (
    <div className="mx-auto flex w-full max-w-md flex-col items-center px-4 py-16 sm:py-24">
      <div className="mb-8 flex h-14 w-14 items-center justify-center rounded-full border border-border bg-muted/40">
        <Loader2 className="h-6 w-6 animate-spin text-foreground" />
      </div>

      <h2 className="text-center text-[20px] font-semibold tracking-tight text-foreground">
        {headline}
      </h2>
      <p className="mt-2 max-w-xs text-center text-[13px] leading-relaxed text-muted-foreground">
        {t('This usually takes a few seconds. Please keep this window open.')}
      </p>

      {showDeletionSummary ? (
        <div className="mt-8 w-full max-w-xs rounded-lg border border-border bg-background/60 p-4">
          <p className="text-[13px] font-medium text-foreground">
            {t('Will be deleted')}
          </p>
          <ul className="mt-2 space-y-1.5">
            {progress.deletedOrganizationName ? (
              <li className="text-[13px] leading-normal text-foreground">
                {progress.deletedOrganizationName} {t('and all its resources')}
              </li>
            ) : null}
            {deletionSummary.map(({ id, label, count, status }) => (
              <li
                key={id}
                className="flex items-start justify-between gap-3 text-[13px] leading-normal"
              >
                <span className="flex min-w-0 items-center gap-2">
                  <span className="flex h-3.5 w-3.5 shrink-0 items-center justify-center">
                    {status === 'done' ? (
                      <Check
                        className="h-3.5 w-3.5 text-green-600 dark:text-green-500"
                        strokeWidth={2.5}
                      />
                    ) : status === 'running' ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin text-foreground" />
                    ) : (
                      <span className="h-1.5 w-1.5 rounded-full bg-muted-foreground/40" />
                    )}
                  </span>
                  <span
                    className={cn(
                      'truncate',
                      status === 'pending'
                        ? 'text-muted-foreground'
                        : 'text-foreground',
                    )}
                  >
                    {t(label)}
                  </span>
                </span>
                <span className="shrink-0 tabular-nums text-muted-foreground">
                  {count}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      <ol className="mt-10 mx-auto w-full max-w-xs space-y-0">
        {steps.map((step, index) => {
          const isComplete = index < activeIndex
          const isCurrent = index === activeIndex
          const isUpcoming = index > activeIndex

          return (
            <li key={step.phase} className="flex gap-3">
              <div className="flex flex-col items-center">
                <div
                  className={cn(
                    'flex h-8 w-8 shrink-0 items-center justify-center rounded-full border-2 text-[12px] font-semibold transition-colors',
                    isComplete &&
                      'border-green-600 bg-green-600 text-white dark:border-green-500 dark:bg-green-500',
                    isCurrent &&
                      'border-primary bg-background text-primary',
                    isUpcoming &&
                      'border-border bg-muted/40 text-muted-foreground',
                  )}
                >
                  {isComplete ? (
                    <Check className="h-4 w-4" strokeWidth={2.5} />
                  ) : isCurrent ? (
                    <Loader2 className="h-4 w-4 animate-spin" />
                  ) : (
                    index + 1
                  )}
                </div>
                {index < steps.length - 1 ? (
                  <div
                    className={cn(
                      'my-1 w-px flex-1 min-h-[2rem]',
                      isComplete ? 'bg-green-600 dark:bg-green-500' : 'bg-border',
                    )}
                  />
                ) : null}
              </div>

              <div className={cn('min-w-0 pb-8', index === steps.length - 1 && 'pb-0')}>
                <p
                  className={cn(
                    'text-[13px] font-semibold',
                    isCurrent ? 'text-foreground' : 'text-muted-foreground',
                  )}
                >
                  {t(step.label)}
                </p>
                <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                  {t(step.description)}
                </p>
              </div>
            </li>
          )
        })}
      </ol>
    </div>
  )
}

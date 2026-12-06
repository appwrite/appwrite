import { useEffect, useMemo, useRef, useState } from 'react'
import {
  useMutation,
  useQueries,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { Building2, Loader2, Lock, UserX } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import { Input } from '@/components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { InitialsAvatar } from '@/components/global/shared/Avatar'
import { DeletionFeedback } from '@/components/global/shared/DeletionFeedback'
import { WarningAlert } from '@/components/global/shared/WarningAlert'
import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  clearConsoleAccountCache,
  organizationOwnersQueryOptions,
  organizationsQueryOptions,
  useOrganizations,
} from '@/lib/react-query/hooks'
import {
  type DeletionFeedbackDraft,
  isDeletionFeedbackReady,
  submitDeletionFeedback,
} from '@/lib/feedback'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { isCloudProfile } from '@/lib/console-profiles'
import { isPayingBillingPlan } from '@/lib/utils/plan-filter'
import {
  getPlanBadgeColor,
  getPlanBadgeStyle,
  getPlanDisplayName,
} from '@/lib/utils/plan-badge'
import { BillingPlanTier } from '@/lib/constants/billing-plan'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { trackEvent } from '@/lib/analytics'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const FEEDBACK_ROUTE = '/account'

/** Used when an organization comes back without plan details. */
const PAID_PLANS = new Set(['start', 'pro', 'core', 'custom'])

/** Plans the self-serve wizard can move down to Free. Custom contracts go through sales. */
const SELF_SERVE_PAID_PLANS = new Set(['start', 'pro', 'core'])

type Step = 'impact' | 'feedback' | 'confirm'

interface DeleteAccountProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * Deletes the signed-in account in steps: what is lost, why they are leaving,
 * then the typed email.
 *
 * Deleting an account leaves its organizations in place. One the person is
 * the only owner of is left without anyone who can manage it, so a paid one
 * would keep billing with no way to stop it: those must be downgraded or
 * deleted first.
 */
export function DeleteAccount({ open, onOpenChange }: DeleteAccountProps) {
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const account = useAuth().account as Models.User<Models.Preferences> | null
  const { features } = useConsoleProfile()
  const collectFeedback = isCloudProfile()

  const { organizations } = useOrganizations()
  const organizationsQuery = useQuery(organizationsQueryOptions())
  const organizationsData = organizationsQuery.data
  // Owners are only looked up while the dialog is open.
  const ownerQueries = useQueries({
    queries: organizations.map((org) => ({
      ...organizationOwnersQueryOptions(org.$id),
      enabled: open,
    })),
  })

  const ownership = useMemo(() => {
    const details = new Map(
      (organizationsData?.teams ?? []).map((team) => [
        team.$id,
        team as { billingPlanDetails?: { price?: number } },
      ]),
    )
    return organizations.map((org, index) => {
      const owners = ownerQueries[index]?.data
      const onlyOwner =
        !!owners &&
        owners.total === 1 &&
        owners.owners[0]?.userId === account?.$id
      const planDetails = details.get(org.$id)?.billingPlanDetails
      const paying =
        features.billing &&
        !org.billingPlanDowngrade &&
        (planDetails
          ? isPayingBillingPlan(planDetails)
          : PAID_PLANS.has(org.plan))
      return { org, onlyOwner, paying }
    })
  }, [organizations, organizationsData, ownerQueries, account, features])

  // The server leaves organizations untouched when an account is deleted,
  // so this check is the only guard: continue only on fresh, complete data.
  const checkingOwnership =
    organizationsQuery.isFetching ||
    ownerQueries.some((query) => query.isFetching)
  const ownershipFailed =
    !organizationsQuery.data ||
    organizationsQuery.isError ||
    ownerQueries.some((query) => query.isError || !query.data)
  const ownershipKnown = !checkingOwnership && !ownershipFailed
  const checkOwnership = () => {
    void organizationsQuery.refetch()
    void queryClient.invalidateQueries({
      queryKey: ['organization', 'owners'],
    })
  }
  const onlyOwnerOf = ownership.filter((entry) => entry.onlyOwner)
  const blocking = onlyOwnerOf.filter((entry) => entry.paying)

  const steps = useMemo<Step[]>(
    () =>
      collectFeedback
        ? ['impact', 'feedback', 'confirm']
        : ['impact', 'confirm'],
    [collectFeedback],
  )
  const [stepIndex, setStepIndex] = useState(0)
  const step = steps[stepIndex]
  const [feedback, setFeedback] = useState<DeletionFeedbackDraft>({
    reason: null,
    message: '',
  })
  const [confirmation, setConfirmation] = useState('')
  const [error, setError] = useState<string | null>(null)
  const feedbackSent = useRef(false)

  // Each opening starts over, so nobody lands on the last step by accident.
  useEffect(() => {
    if (!open) return
    setStepIndex(0)
    setConfirmation('')
    setError(null)
    checkOwnership()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])

  const deleteMutation = useMutation({
    mutationFn: async () => {
      // Feedback goes first: once the account is gone there is no session.
      if (collectFeedback && feedback.reason && !feedbackSent.current) {
        try {
          await submitDeletionFeedback({
            subject: 'account',
            reason: feedback.reason,
            message: feedback.message,
            email: account?.email ?? '',
            name: account?.name,
            route: FEEDBACK_ROUTE,
          })
          feedbackSent.current = true
        } catch {
          // Deleting must not depend on the feedback service being up.
        }
      }
      await sdk.forConsole.account.delete()
    },
    onSuccess: () => {
      trackEvent('Resource Deleted', {
        resource: 'account',
        reason: feedback.reason ?? undefined,
        organizations: organizations.length,
      })
      clearConsoleAccountCache()
      queryClient.removeQueries({ queryKey: ['account', 'console'] })
      toast.success(t('Account was deleted'))
      // The session is gone with the account.
      window.location.href = '/sign-in'
    },
    onError: (deleteError) => {
      setError(getErrorMessage(deleteError, t('Failed to delete account')))
    },
  })

  const downgrade = (orgId: string) => {
    onOpenChange(false)
    navigate({
      to: '/upgrade',
      search: { orgId, plan: BillingPlanTier.Tier0 },
    })
  }

  const confirmationValue = account?.email || account?.name || ''
  const confirmed = !!confirmationValue && confirmation === confirmationValue
  const canContinue =
    (step === 'impact' && ownershipKnown && blocking.length === 0) ||
    (step === 'feedback' && isDeletionFeedbackReady(feedback))
  const isLastStep = stepIndex === steps.length - 1

  const header = {
    impact: {
      title: t('Delete account'),
      description: t('Review what is deleted before you continue.'),
    },
    feedback: {
      title: t('Why are you deleting your account?'),
      description: t(
        'Tell us what made you leave. The Appwrite team reads every answer.',
      ),
    },
    confirm: {
      title: t('Confirm deletion'),
      description: t(
        'This permanently deletes your account. It cannot be undone.',
      ),
    },
  }[step]

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg p-0 max-h-[90dvh] flex flex-col">
        <DialogHeader className="px-6 pt-6 pb-4 text-start shrink-0">
          <p className="text-[12px] font-medium text-muted-foreground">
            {t('Step {current} of {total}')
              .replace('{current}', String(stepIndex + 1))
              .replace('{total}', String(steps.length))}
          </p>
          <DialogTitle>{header.title}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {header.description}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border shrink-0" />
        <div className="px-6 py-4 overflow-y-auto min-h-0">
          {step === 'impact' && (
            <div className="space-y-4">
              <ul className="space-y-3">
                <Consequence icon={UserX}>
                  {t(
                    'Your profile, sessions, and sign-in methods are deleted.',
                  )}
                </Consequence>
                {organizations.length > 0 && (
                  <Consequence icon={Building2}>
                    {organizations.length === 1
                      ? t('You lose access to your organization.')
                      : t('You lose access to {count} organizations.').replace(
                          '{count}',
                          String(organizations.length),
                        )}
                  </Consequence>
                )}
                <Consequence icon={Lock}>
                  {t('Deleted accounts cannot be recovered.')}
                </Consequence>
              </ul>

              {checkingOwnership && (
                <div className="flex items-center gap-2 text-[13px] text-muted-foreground">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  {t('Checking your organizations...')}
                </div>
              )}

              {!checkingOwnership && ownershipFailed && (
                <WarningAlert title={t("Couldn't check your organizations")}>
                  <p>
                    {t(
                      'Your account can only be deleted once we know no paid organization is left without an owner.',
                    )}
                  </p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mt-2 h-8 text-[13px]"
                    onClick={checkOwnership}
                  >
                    {t('Try again')}
                  </Button>
                </WarningAlert>
              )}

              {ownershipKnown && onlyOwnerOf.length > 0 && (
                <div>
                  <p className="text-[13px] font-medium text-foreground">
                    {t("Organizations you're the only owner of")}
                  </p>
                  <p className="mt-1 text-[13px] text-muted-foreground">
                    {t(
                      'Deleting your account does not delete them. They stay behind without an owner, and no one can manage them or their billing. Delete them first, or make another member an owner.',
                    )}
                  </p>
                  <div className="mt-3 divide-y divide-border rounded-lg border border-border">
                    {onlyOwnerOf.map(({ org, paying }) => (
                      <div
                        key={org.$id}
                        className="flex flex-wrap items-center gap-3 px-3 py-2.5"
                      >
                        <InitialsAvatar name={org.name} size="sm" />
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <p className="truncate text-[13px] font-medium text-foreground">
                              {org.name}
                            </p>
                            {features.billing && (
                              <Badge
                                variant="outline"
                                className={cn(
                                  'shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium leading-none',
                                  getPlanBadgeColor(org.plan),
                                )}
                                style={getPlanBadgeStyle(org.plan)}
                              >
                                {getPlanDisplayName(org.plan)}
                              </Badge>
                            )}
                          </div>
                          {paying && (
                            <p className="mt-0.5 text-[12px] text-red-600 dark:text-red-400">
                              {t(
                                'Keeps billing after your account is deleted.',
                              )}
                            </p>
                          )}
                        </div>
                        <div className="flex items-center gap-2">
                          {paying && SELF_SERVE_PAID_PLANS.has(org.plan) && (
                            <Button
                              variant="outline"
                              size="sm"
                              className="h-8 text-[13px]"
                              onClick={() => downgrade(org.$id)}
                              {...analyticsAttrs('delete-downgrade-instead')}
                            >
                              {t('Downgrade')}
                            </Button>
                          )}
                          <Button
                            asChild
                            variant="outline"
                            size="sm"
                            className="h-8 text-[13px]"
                          >
                            <Link
                              to="/organizations/$orgId/settings"
                              params={{ orgId: org.$id }}
                              onClick={() => onOpenChange(false)}
                            >
                              {t('Manage')}
                            </Link>
                          </Button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {ownershipKnown && blocking.length > 0 && (
                <WarningAlert
                  title={t('Downgrade or delete paid organizations first')}
                >
                  {t(
                    "You're the only owner of organizations on a paid plan. After your account is gone they would keep billing, with no one able to sign in and stop it.",
                  )}
                </WarningAlert>
              )}
            </div>
          )}

          {step === 'feedback' && (
            <DeletionFeedback value={feedback} onChange={setFeedback} />
          )}

          {step === 'confirm' && (
            <div>
              <label
                htmlFor="delete-account-confirmation"
                className="text-[13px] text-muted-foreground"
              >
                {t('Type')}{' '}
                <span className="rounded bg-muted px-1.5 py-0.5 font-mono font-medium text-foreground">
                  {confirmationValue}
                </span>{' '}
                {t('to confirm')}
              </label>
              <Input
                id="delete-account-confirmation"
                value={confirmation}
                onChange={(event) => setConfirmation(event.target.value)}
                autoComplete="off"
                className="mt-2 h-9 text-[13px]"
              />
              {error && (
                <div className="mt-4 rounded-md border border-destructive/20 bg-destructive/10 p-3">
                  <p className="text-[13px] text-destructive">{error}</p>
                </div>
              )}
            </div>
          )}
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end shrink-0">
          <Button
            variant="outline"
            size="sm"
            className="h-9 text-[13px]"
            onClick={() =>
              stepIndex === 0
                ? onOpenChange(false)
                : setStepIndex((index) => index - 1)
            }
          >
            {stepIndex === 0 ? t('Cancel') : t('Back')}
          </Button>
          {isLastStep ? (
            <Button
              variant="destructive"
              size="sm"
              className="h-9 text-[13px]"
              disabled={!confirmed || deleteMutation.isPending}
              onClick={() => {
                setError(null)
                deleteMutation.mutate()
              }}
            >
              {t('Delete account')}
            </Button>
          ) : (
            <Button
              size="sm"
              className="h-9 text-[13px]"
              disabled={!canContinue}
              onClick={() => setStepIndex((index) => index + 1)}
            >
              {t('Continue')}
            </Button>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}

function Consequence({
  icon: Icon,
  children,
}: {
  icon: LucideIcon
  children: ReactNode
}) {
  return (
    <li className="flex gap-3 text-[13px] text-foreground">
      <Icon className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">{children}</div>
    </li>
  )
}

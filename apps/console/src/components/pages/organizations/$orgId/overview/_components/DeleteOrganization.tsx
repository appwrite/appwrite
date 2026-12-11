import { useEffect, useMemo, useRef, useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { CreditCard, FolderX, Loader2, Lock, Users } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { AppwriteException, Query, type Models } from '@appwrite.io/console'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import { Input } from '@/components/ui/input'
import { listConsoleProjects } from '@/lib/appwrite/console-projects'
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
  deleteOrganization,
  formatProjectNameForDisplay,
  organizationQueryOptions,
  organizationsQueryOptions,
  useOrganizationPlan,
  useOrganizations,
} from '@/lib/react-query/hooks'
import { submitDeletionFeedback } from '@/lib/feedback'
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

const FEEDBACK_ROUTE = '/organizations/$orgId/settings'
const PROJECT_PREVIEW_LIMIT = 5

/** Plans the self-serve wizard can move down to Free. Custom contracts go through sales. */
const SELF_SERVE_PAID_PLANS = new Set(['start', 'pro', 'core'])

type Step = 'impact' | 'feedback' | 'confirm'

interface DeleteOrganizationProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  organizationId: string
  /** Runs before the console moves away from the deleted organization. */
  onDeleted: () => void
}

/**
 * Deletes an organization in steps: what is lost (and, for a paid plan, the
 * option to downgrade instead), why they are leaving, then the typed name.
 */
export function DeleteOrganization({
  open,
  onOpenChange,
  organizationId,
  onDeleted,
}: DeleteOrganizationProps) {
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const account = useAuth().account as Models.User<Models.Preferences> | null
  const { features } = useConsoleProfile()
  const collectFeedback = isCloudProfile()

  const { organizations } = useOrganizations()
  const organization = organizations.find((org) => org.$id === organizationId)
  const { plan } = useOrganizationPlan(features.billing ? organizationId : null)
  // Its own query: the shared project list reports a failed request as an
  // empty organization, and this dialog must never say there is nothing to lose.
  const projectsQuery = useQuery({
    queryKey: ['organization', 'deletion-projects', organizationId],
    queryFn: () =>
      listConsoleProjects({
        queries: [
          Query.equal('teamId', organizationId),
          Query.limit(PROJECT_PREVIEW_LIMIT),
        ],
      }),
    enabled: open && !!organizationId,
    staleTime: 0,
    gcTime: 0,
    retry: false,
  })
  // A failed refetch keeps the last list, which may be out of date.
  const projectsFailed = projectsQuery.isError || !projectsQuery.data
  const projectsData = projectsFailed ? undefined : projectsQuery.data
  const projectsReady = !projectsFailed && !projectsQuery.isFetching

  const projects = projectsData?.projects ?? []
  const projectsTotal = projectsData?.total ?? projects.length
  const membersTotal = organization?.members ?? 0
  const name = organization?.name ?? ''
  const paying = features.billing && isPayingBillingPlan(plan)
  const canDowngrade =
    paying &&
    !organization?.billingPlanDowngrade &&
    SELF_SERVE_PAID_PLANS.has(organization?.plan ?? '')

  const steps = useMemo<Step[]>(
    () =>
      collectFeedback
        ? ['impact', 'feedback', 'confirm']
        : ['impact', 'confirm'],
    [collectFeedback],
  )
  const [stepIndex, setStepIndex] = useState(0)
  const step = steps[stepIndex]
  const [feedback, setFeedback] = useState('')
  const [confirmation, setConfirmation] = useState('')
  const [error, setError] = useState<string | null>(null)
  const feedbackSent = useRef(false)

  // Each opening starts over, so nobody lands on the last step by accident.
  useEffect(() => {
    if (!open) return
    setStepIndex(0)
    setConfirmation('')
    setError(null)
  }, [open])

  const deleteMutation = useMutation({
    mutationFn: async () => {
      if (collectFeedback && feedback.trim() && !feedbackSent.current) {
        try {
          await submitDeletionFeedback({
            subject: 'organization',
            message: feedback,
            email: account?.email ?? '',
            name: account?.name,
            organizationId,
            route: FEEDBACK_ROUTE,
          })
          feedbackSent.current = true
        } catch {
          // Deleting must not depend on the feedback service being up.
        }
      }
      await deleteOrganization(organizationId)
    },
    onSuccess: () => {
      onDeleted()
      trackEvent('Resource Deleted', {
        resource: 'organization',
        feedback: feedback.trim().length > 0,
        paying,
        downgradeOffered: canDowngrade,
      })
      // `/` resolves the landing org through these caches. A stale entry
      // would pass the deleted org as accessible or pick it from the list,
      // leaving the user on a dead org instead of provisioning a new one.
      queryClient.removeQueries({
        queryKey: organizationQueryOptions(organizationId).queryKey,
        exact: true,
      })
      queryClient.setQueryData(
        organizationsQueryOptions().queryKey,
        (current) =>
          current && {
            ...current,
            teams: current.teams.filter((team) => team.$id !== organizationId),
            total: Math.max(0, current.total - 1),
          },
      )
      queryClient.invalidateQueries({ queryKey: ['organizations', 'console'] })
      toast.success(t('Organization deleted successfully'))
      onOpenChange(false)

      const remaining = organizations.filter(
        (org) => org.$id !== organizationId,
      )
      if (remaining.length > 0) {
        navigate({
          to: '/organizations/$orgId',
          params: { orgId: remaining[0].$id },
          replace: true,
        })
      } else {
        navigate({ to: '/', replace: true })
      }
    },
    onError: (deleteError) => {
      setError(getErrorMessage(deleteError, t('Failed to delete organization')))
    },
  })

  const domainBlocksDeletion =
    !!error &&
    deleteMutation.error instanceof AppwriteException &&
    deleteMutation.error.code === 409 &&
    deleteMutation.error.type === 'domain_already_owned'

  const downgrade = () => {
    onOpenChange(false)
    navigate({
      to: '/upgrade',
      search: { orgId: organizationId, plan: BillingPlanTier.Tier0 },
    })
  }

  const canContinue =
    (step === 'impact' && projectsReady) || step === 'feedback'
  const confirmed = !!name && confirmation === name
  const isLastStep = stepIndex === steps.length - 1

  const header = {
    impact: {
      title: t('Delete organization'),
      description: t('Review what is deleted before you continue.'),
    },
    feedback: {
      title: t('Why are you deleting this organization?'),
      description: t(
        'Tell us what made you leave. The Appwrite team reads every answer.',
      ),
    },
    confirm: {
      title: t('Confirm deletion'),
      description: t(
        'This permanently deletes the organization and everything in it. It cannot be undone.',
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
              {canDowngrade && (
                <div className="rounded-lg border border-border bg-muted/40 p-4">
                  <p className="text-[13px] font-medium text-foreground">
                    {t('Downgrade instead?')}
                  </p>
                  <p className="mt-1 text-[13px] text-muted-foreground">
                    {t(
                      "Switch to the Free plan to stop paying and keep your projects. If you're over the Free plan limits, the downgrade walks you through what to remove.",
                    )}
                  </p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mt-3 h-8 text-[13px]"
                    onClick={downgrade}
                    {...analyticsAttrs('delete-downgrade-instead')}
                  >
                    {t('Downgrade to Free')}
                  </Button>
                </div>
              )}

              <div className="flex items-center gap-3 rounded-lg border border-border p-3">
                <InitialsAvatar name={name} size="sm" />
                <p className="min-w-0 flex-1 truncate text-[13px] font-medium text-foreground">
                  {name}
                </p>
                {organization && features.billing && (
                  <Badge
                    variant="outline"
                    className={cn(
                      'shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium leading-none',
                      getPlanBadgeColor(organization.plan),
                    )}
                    style={getPlanBadgeStyle(organization.plan)}
                  >
                    {getPlanDisplayName(organization.plan)}
                  </Badge>
                )}
              </div>

              <ul className="space-y-3">
                <Consequence icon={FolderX}>
                  {projectsQuery.isFetching ? (
                    <span className="flex items-center gap-2 text-muted-foreground">
                      <Loader2 className="h-4 w-4 animate-spin" />
                      {t('Checking projects...')}
                    </span>
                  ) : !projectsData ? (
                    <WarningAlert
                      title={t("Couldn't load this organization's projects")}
                    >
                      <p>
                        {t(
                          'Check which projects are deleted before you continue.',
                        )}
                      </p>
                      <Button
                        variant="outline"
                        size="sm"
                        className="mt-2 h-8 text-[13px]"
                        onClick={() => void projectsQuery.refetch()}
                      >
                        {t('Try again')}
                      </Button>
                    </WarningAlert>
                  ) : projectsTotal > 0 ? (
                    <>
                      {projectsTotal === 1
                        ? t(
                            '1 project is deleted, with all its databases, files, functions, sites, and users.',
                          )
                        : t(
                            '{count} projects are deleted, with all their databases, files, functions, sites, and users.',
                          ).replace('{count}', String(projectsTotal))}
                      <span className="mt-1.5 flex flex-wrap gap-1">
                        {projects
                          .slice(0, PROJECT_PREVIEW_LIMIT)
                          .map((project) => (
                            <span
                              key={project.$id}
                              className="max-w-[180px] truncate rounded bg-muted px-1.5 py-0.5 text-[12px] font-medium text-foreground"
                              title={project.name}
                            >
                              {formatProjectNameForDisplay(project.name)}
                            </span>
                          ))}
                        {projectsTotal > PROJECT_PREVIEW_LIMIT && (
                          <span className="px-1 py-0.5 text-[12px] text-muted-foreground">
                            {t('+{count} more').replace(
                              '{count}',
                              String(projectsTotal - PROJECT_PREVIEW_LIMIT),
                            )}
                          </span>
                        )}
                      </span>
                    </>
                  ) : (
                    t('This organization has no projects.')
                  )}
                </Consequence>
                <Consequence icon={Users}>
                  {membersTotal > 1
                    ? t(
                        'All {count} members, including you, lose access.',
                      ).replace('{count}', String(membersTotal))
                    : t('You lose access to this organization.')}
                </Consequence>
                {paying && (
                  <Consequence icon={CreditCard}>
                    {t(
                      'The {plan} plan ends and billing for this organization stops.',
                    ).replace(
                      '{plan}',
                      plan?.name ||
                        getPlanDisplayName(organization?.plan ?? 'pro'),
                    )}
                  </Consequence>
                )}
                <Consequence icon={Lock}>
                  {t('Deleted data cannot be recovered.')}
                </Consequence>
              </ul>
            </div>
          )}

          {step === 'feedback' && (
            <DeletionFeedback value={feedback} onChange={setFeedback} />
          )}

          {step === 'confirm' && (
            <div>
              <label
                htmlFor="delete-organization-confirmation"
                className="text-[13px] text-muted-foreground"
              >
                {t('Type')}{' '}
                <span className="rounded bg-muted px-1.5 py-0.5 font-mono font-medium text-foreground">
                  {name}
                </span>{' '}
                {t('to confirm')}
              </label>
              <Input
                id="delete-organization-confirmation"
                value={confirmation}
                onChange={(event) => setConfirmation(event.target.value)}
                placeholder={t('Enter organization name')}
                autoComplete="off"
                className="mt-2 h-9 text-[13px]"
              />
              {error && (
                <div className="mt-4 rounded-md border border-destructive/20 bg-destructive/10 p-3">
                  <p role="alert" className="text-[13px] text-destructive">
                    {error}
                  </p>
                  {domainBlocksDeletion && (
                    <Link
                      to="/organizations/$orgId/domains"
                      params={{ orgId: organizationId }}
                      onClick={() => onOpenChange(false)}
                      className="mt-2 inline-block text-[13px] font-medium underline"
                    >
                      {t('View domains')}
                    </Link>
                  )}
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
              disabled={
                !confirmed || deleteMutation.isPending || domainBlocksDeletion
              }
              onClick={() => {
                setError(null)
                deleteMutation.mutate()
              }}
            >
              {t('Delete organization')}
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

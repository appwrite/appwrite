import { useEventCallback } from '@/hooks/use-event-callback'
import { useEffect, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { BeepCallout } from '@/components/global/shared/BeepPromotion'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { monitorCaps } from '@/lib/alerts/plan-limits'
import {
  getPlanAddonCurrency,
  getPlanAddonIncludedCount,
  getPlanAddonPrice,
} from '@/lib/billing/plan-addon-charge'
import {
  organizationProbeCountQueryOptions,
  usageMonitorCountQueryOptions,
  useCreateMonitor,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import { getErrorMessage, isPlanLimitError } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { ProbeType } from '@/lib/appwrite/monitors'
import { PlanAllowance } from './_components/PlanAllowance'
import {
  MonitorTypePicker,
  ProbeFields,
  emptyProbeForm,
  probeFormError,
  probeInputFromForm,
  type ProbeForm,
} from './ProbeFields'
import {
  RuleFields,
  SectionHeading,
  emptyRuleForm,
  ruleFormError,
  monitorInputFromForm,
  type RuleForm,
} from './RuleFields'
import { rememberAnalyticsAction } from '@/lib/analytics'
import { ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import { useAnalytics } from '@/hooks/use-analytics'

interface CreateAlertProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  /** Fields a template or a usage page fills in before the form opens. */
  initial?: Partial<RuleForm>
  /** What the new monitor checks when the form opens; usage by default. */
  initialType?: 'usage' | ProbeType
  /** Fields a shortcut fills in when the form opens on a synthetic check. */
  initialProbe?: Partial<ProbeForm>
}

export function CreateMonitor({
  open,
  onOpenChange,
  projectId,
  initial,
  initialType = 'usage',
  initialProbe,
}: CreateAlertProps) {
  const t = useT()
  const { isCloud } = useConsoleProfile()
  const navigate = useNavigate()
  const { track } = useAnalytics()
  const { project } = useProject(projectId)
  const createMutation = useCreateMonitor(projectId)
  const organizationId = project?.teamId
  const { plan } = useOrganizationPlan(organizationId)
  const { data: usageCount } = useQuery({
    ...usageMonitorCountQueryOptions(projectId),
    enabled: open,
  })
  const { data: probeCount } = useQuery({
    ...organizationProbeCountQueryOptions(organizationId),
    enabled: open && isCloud && !!organizationId,
  })
  const { usageLimit, usageAtLimit, probeLimit, probesAtLimit, probesAllowed } =
    monitorCaps(plan, usageCount, probeCount)
  const probesLocked = isCloud && !probesAllowed
  const [type, setType] = useState<'usage' | ProbeType>(initialType)
  const [form, setForm] = useState<RuleForm>(emptyRuleForm)
  const [probe, setProbe] = useState<ProbeForm>(() => emptyProbeForm('http'))

  const initializeForm = useEventCallback(() => {
    // With no usage monitor left on the plan, a blank form starts on a synthetic check.
    const start = probesLocked
      ? 'usage'
      : initialType === 'usage' && usageAtLimit && !initial && isCloud
        ? 'http'
        : initialType
    setType(start)
    setForm({ ...emptyRuleForm(), ...initial })
    setProbe(
      start === 'usage'
        ? emptyProbeForm('http')
        : { ...emptyProbeForm(start), ...initialProbe },
    )
  })

  // Late plan data must not replace the fields the user has started editing.
  useEffect(() => {
    if (open) initializeForm()
  }, [open, initial, initialType, initialProbe, initializeForm])

  useEffect(() => {
    // A plan that loads after the form opened can still take synthetic checks away.
    if (probesLocked && type !== 'usage') setType('usage')
  }, [probesLocked, type])

  const handleTypeChange = (next: 'usage' | ProbeType) => {
    setType(next)
    // Notification settings carry over; the target starts over for the new type.
    if (next !== 'usage') {
      setProbe((current) => ({
        ...emptyProbeForm(next),
        name: current.name,
        notify: current.notify,
        recipients: current.recipients,
        escalationId: current.escalationId,
        severity: current.severity,
        cooldown: current.cooldown,
        interval: current.interval,
        timeout: current.timeout,
      }))
    }
  }

  const probesIncluded = getPlanAddonIncludedCount(plan, 'probes')
  const probePrice = getPlanAddonPrice(plan, 'probes')
  const allowance =
    type === 'usage'
      ? usageAtLimit
        ? t('Usage monitors: {used} of {limit} allowed on your plan.')
            .replace('{used}', String(usageCount))
            .replace('{limit}', String(usageLimit))
        : null
      : probeCount === undefined
        ? null
        : probesAtLimit
          ? t('Synthetic checks: {used} of {limit} allowed on your plan.')
              .replace('{used}', String(probeCount))
              .replace('{limit}', String(probeLimit))
          : probePrice > 0 && probesIncluded !== null
            ? `${t('Synthetic checks: {used} of {included} included.')
                .replace('{used}', String(probeCount))
                .replace('{included}', String(probesIncluded))} ${t(
                'Each extra check costs {price} per month.',
              ).replace(
                '{price}',
                formatCurrency(
                  probePrice,
                  getPlanAddonCurrency(plan, 'probes'),
                ),
              )}`
            : null

  const limitError =
    type === 'usage'
      ? usageAtLimit
        ? t('Upgrade your plan to add more usage monitors.')
        : undefined
      : probesAtLimit
        ? t('Upgrade your plan to add more synthetic checks.')
        : undefined
  const error =
    limitError ??
    (type === 'usage' ? ruleFormError(form, t) : probeFormError(probe, t))
  const isPending = createMutation.isPending

  const handleOpenChange = (next: boolean) => {
    if (!isPending) onOpenChange(next)
  }

  const handleCreate = (event: React.FormEvent) => {
    event.preventDefault()
    if (error) return
    const input =
      type === 'usage'
        ? monitorInputFromForm(form, t)
        : probeInputFromForm(probe)
    createMutation.mutate(input, {
      onSuccess: (monitor) => {
        toast.success(t('Monitor has been created'))
        onOpenChange(false)
        void navigate({
          to: '/projects/$projectId/monitors/$monitorId',
          params: { projectId, monitorId: monitor.$id },
        })
      },
      onError: (err: Error) => {
        const message = getErrorMessage(err, t('Failed to create monitor'))
        const orgId = project?.teamId
        if (isPlanLimitError(err) && orgId) {
          toast.error(message, {
            action: {
              label: t('Upgrade'),
              onClick: () => {
                track(ANALYTICS_ACTIONS['monitor-limit-toast-upgrade'], {
                  action: 'monitor-limit-toast-upgrade',
                })
                // The toast's button has no tag: say what opens the page.
                rememberAnalyticsAction('monitor-limit-toast-upgrade')
                void navigate({ to: '/upgrade', search: { orgId } })
              },
            },
          })
          return
        }
        toast.error(message)
      },
    })
  }

  if (!open) return null

  return (
    <WizardLayout
      title={t('Create monitor')}
      fullscreen
      onClose={() => handleOpenChange(false)}
      useSidebar={false}
      maxWidth="max-w-3xl"
      footerAlign="right"
      footer={
        <>
          <Button
            type="button"
            variant="outline"
            onClick={() => handleOpenChange(false)}
            disabled={isPending}
          >
            {t('Cancel')}
          </Button>
          {error ? (
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex">
                  <Button
                    type="submit"
                    form={FORM_ID}
                    disabled
                    className="w-full"
                  >
                    {t('Create')}
                  </Button>
                </span>
              </TooltipTrigger>
              <TooltipContent side="top">{error}</TooltipContent>
            </Tooltip>
          ) : (
            <Button type="submit" form={FORM_ID} disabled={isPending}>
              {t('Create')}
            </Button>
          )}
        </>
      }
    >
      <form id={FORM_ID} onSubmit={handleCreate} className="space-y-10">
        {isCloud && (
          <section>
            <SectionHeading title={t('Type')} />
            <MonitorTypePicker
              value={type}
              onChange={handleTypeChange}
              disabled={isPending}
              probesLocked={probesLocked}
            />
          </section>
        )}
        {probesLocked && organizationId && (
          <PlanAllowance
            message={t(
              'HTTP, DNS, TCP and SMTP monitors are available on paid plans.',
            )}
            organizationId={organizationId}
            upgrade
          />
        )}
        {allowance && organizationId && (
          <PlanAllowance
            message={allowance}
            organizationId={organizationId}
            upgrade={type === 'usage' ? usageAtLimit : probesAtLimit}
          />
        )}
        {type === 'usage' ? (
          <RuleFields
            projectId={projectId}
            form={form}
            onChange={(changes) =>
              setForm((current) => ({ ...current, ...changes }))
            }
            disabled={isPending}
            suggestThreshold={initial?.threshold === undefined}
          />
        ) : (
          <ProbeFields
            projectId={projectId}
            form={probe}
            onChange={(changes) =>
              setProbe((current) => ({ ...current, ...changes }))
            }
            disabled={isPending}
          />
        )}
        <BeepCallout source="create-monitor" />
      </form>
    </WizardLayout>
  )
}

const FORM_ID = 'create-monitor'

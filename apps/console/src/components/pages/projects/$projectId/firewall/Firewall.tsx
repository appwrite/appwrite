import { useNavigate } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Shield } from 'lucide-react'
import { getIntlLocale } from '@/lib/i18n/date-format'
import {
  firewallRulesQueryOptions,
  useProject,
  useOrganizationPlan,
  useOrganizationScopes,
} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { canWriteRules } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getBillingPlanResourceLimit } from '@/lib/billing/project-breakdown-resources'
import { resolveOrganizationPlanDisplayLabel } from '@/lib/utils/plan-filter'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { PlanLimitWarning } from '../shared/PlanLimitWarning'
import { TrafficOverview } from './TrafficOverview'
import { RulesList } from './Rules'
import { AttackModeBanner } from './_components/AttackMode'
import {
  firewallListSearch,
  type FirewallResourceSelection,
} from '@/lib/firewall/conditions'

interface FirewallProps {
  projectId: string
  /** The scope this tab manages: a function, a site, or the project API. */
  resourceSelection: FirewallResourceSelection
}

/**
 * Firewall tab of a function, a site, or the project Firewall page (API):
 * traffic for the scope, then its rules.
 */
export function Firewall({ projectId, resourceSelection }: FirewallProps) {
  const t = useT()
  const navigate = useNavigate()

  const { project } = useProject(projectId)
  const { plan: organizationPlan } = useOrganizationPlan(project?.teamId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteRules(access, features)

  // Unfiltered total for plan limit checks (the limit counts every scope).
  const { data: totalRulesData } = useQuery(
    firewallRulesQueryOptions(projectId, 0, DEFAULT_PAGE_SIZE, undefined),
  )
  const totalRulesCount = totalRulesData?.total || 0

  const wafRulesLimit =
    getBillingPlanResourceLimit(organizationPlan, 'wafRules') ?? 0

  const noCreatePermission = !canWrite
  const isAtPlanLimit = wafRulesLimit > 0 && totalRulesCount >= wafRulesLimit
  const isCreateDisabled = noCreatePermission || isAtPlanLimit
  const createDisabledTooltip = noCreatePermission
    ? t("You don't have permission to create firewall rules.")
    : isAtPlanLimit
      ? t("You've reached the limit for this resource on your plan")
      : undefined

  const planName = resolveOrganizationPlanDisplayLabel({
    planName: organizationPlan?.name ?? null,
    planId: organizationPlan?.$id,
  })

  const rulesLimitIndicator =
    wafRulesLimit > 0 ? (
      <TooltipProvider delayDuration={0}>
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              className={cn(
                'inline-flex max-w-[10.5rem] shrink-0 items-center gap-1.5 rounded-md px-1.5 py-1 text-start sm:max-w-[13rem]',
                'border border-transparent text-muted-foreground',
                'hover:border-border hover:bg-muted/50 hover:text-foreground',
                'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
              )}
            >
              <Shield className="h-3.5 w-3.5 shrink-0 text-blue-600 dark:text-blue-400" />
              <span className="min-w-0 truncate text-[11px] leading-tight">
                <span className="text-muted-foreground">{t('Rules')} </span>
                <span className="font-medium text-foreground">
                  {totalRulesCount.toLocaleString(getIntlLocale())}/
                  {wafRulesLimit.toLocaleString(getIntlLocale())}
                </span>
              </span>
            </button>
          </TooltipTrigger>
          <TooltipContent
            side="bottom"
            align="start"
            className="max-w-sm text-[12px] leading-snug text-balance"
          >
            <p className="font-medium text-background">{t('Firewall rules')}</p>
            <p className="mt-1.5 text-background/85">
              {t('Your plan')} ({planName}) {t('includes up to')}{' '}
              <span className="font-medium text-background">
                {wafRulesLimit.toLocaleString(getIntlLocale())}
              </span>{' '}
              {t('firewall rules')}.
            </p>
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
    ) : null

  return (
    <div className="flex-1">
      {project &&
      organizationPlan !== undefined &&
      totalRulesData !== undefined ? (
        <PlanLimitWarning
          currentCount={totalRulesCount}
          limit={wafRulesLimit}
          planName={planName}
          resourceName="firewall rules"
          resourceNameSingular="firewall rule"
          orgId={project?.teamId}
          fullWidth={false}
        />
      ) : null}

      <AttackModeBanner
        projectId={projectId}
        resourceSelection={resourceSelection}
        canWrite={canWrite}
      />

      <TrafficOverview resourceSelection={resourceSelection} />

      <div className="mx-auto w-full max-w-7xl space-y-6 px-4 py-6 sm:px-6">
        <RulesList
          projectId={projectId}
          canWrite={canWrite}
          resourceSelection={resourceSelection}
          createDisabled={isCreateDisabled}
          createDisabledTooltip={createDisabledTooltip}
          limitIndicator={rulesLimitIndicator}
          onCreate={() =>
            navigate({
              to: '/projects/$projectId/firewall/create',
              params: { projectId },
              search: firewallListSearch(resourceSelection),
            })
          }
        />
      </div>
    </div>
  )
}

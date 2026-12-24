import { useId, useMemo, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import {
  organizationBillingAggregationQueryOptions,
  organizationQueryOptions,
  useOrganizationPlan,
} from '@/lib/react-query/hooks'
import {
  buildOrganizationUsageCategoriesFromAggregation,
  type BillingProjectResourceFormat,
} from '@/lib/billing/project-breakdown-resources'
import {
  getUsageLimits,
  type UsageLimit,
  type UsageLimitSource,
} from '@/lib/billing/usage-limits'
import {
  formatCompactBytes,
  formatCompactCount,
} from '@/lib/usage/format-metric'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type UsageLimitsProps = {
  orgId: string
  /** Active projects in the organization, counted against the plan's project limit. */
  projectsCount: number
  className?: string
}

/** Rows shown before Show more: the limits closest to being reached. */
const COLLAPSED_ROWS = 7

/**
 * Condensed view of the organization's usage against its plan limits for the
 * projects list. The resources closest to their limit come first, so a Free
 * organization sees what is about to stop before anything else.
 */
export function UsageLimits({
  orgId,
  projectsCount,
  className,
}: UsageLimitsProps) {
  const t = useT()
  const listId = useId()
  const [expanded, setExpanded] = useState(false)
  const { data: organization, isLoading: organizationLoading } = useQuery(
    organizationQueryOptions(orgId),
  )
  const { plan } = useOrganizationPlan(orgId)
  // Same query as the billing page, so the two share the cache.
  const {
    data: aggregation,
    isLoading: aggregationLoading,
    isError: aggregationError,
  } = useQuery(
    organizationBillingAggregationQueryOptions(
      orgId,
      organization?.billingAggregationId,
    ),
  )

  const limits = useMemo(() => {
    const projectsLimit = Number(
      plan?.addons?.projects?.limit ?? plan?.addons?.projects?.planIncluded,
    )
    const sources: UsageLimitSource[] = [
      {
        resourceId: 'projects',
        name: 'Projects',
        usage: projectsCount,
        limit: Number.isFinite(projectsLimit) ? projectsLimit : null,
        formatType: 'number',
      },
    ]
    if (!aggregationError) {
      for (const category of buildOrganizationUsageCategoriesFromAggregation(
        aggregation?.resources,
        plan,
      )) {
        sources.push(...category.resources)
      }
    }
    return getUsageLimits(sources)
  }, [aggregation?.resources, aggregationError, plan, projectsCount])

  // The aggregation id comes with the organization, so usage is loading
  // until both are in. The plan alone decides which rows exist, so the
  // skeleton takes the same rows and height as the loaded card.
  const loading = organizationLoading || aggregationLoading
  const collapsible = limits.length > COLLAPSED_ROWS
  const visibleLimits = expanded ? limits : limits.slice(0, COLLAPSED_ROWS)
  const resetsAt = organization?.billingNextInvoiceDate
  const [beforeReset, afterReset = ''] = t('Resets {date}').split('{date}')

  return (
    <aside
      aria-labelledby="usage-limits-title"
      className={cn(
        'overflow-hidden rounded-xl border border-border bg-card/50',
        className,
      )}
      data-usage-limits
    >
      <div className="px-4 py-3">
        <h2
          id="usage-limits-title"
          className="text-[13px] font-semibold text-foreground"
        >
          {t('Plan usage')}
        </h2>
        <p className="mt-1 text-[12px] text-muted-foreground">
          {t('Free plan')}
          {resetsAt ? (
            <>
              {' · '}
              {beforeReset}
              <DateTooltip date={resetsAt} />
              {afterReset}
            </>
          ) : null}
        </p>
      </div>
      <div className="border-t border-border" />
      <TooltipProvider delayDuration={0}>
        <div className="space-y-3 px-4 py-3">
          {loading ? (
            <>
              <ul className="space-y-3" aria-busy="true">
                {Array.from(
                  { length: Math.min(COLLAPSED_ROWS, limits.length) },
                  (_, index) => (
                    <li key={index} className="space-y-1.5">
                      <div className="flex h-[18px] items-center">
                        <Skeleton className="h-3 w-24" />
                      </div>
                      <Skeleton className="h-1.5 w-full rounded-full" />
                    </li>
                  ),
                )}
              </ul>
              {collapsible && (
                <div className="flex h-[18px] items-center">
                  <Skeleton className="h-3 w-16" />
                </div>
              )}
            </>
          ) : (
            <>
              <ul id={listId} className="space-y-3">
                {visibleLimits.map((limit) => (
                  <UsageLimitRow key={limit.resourceId} limit={limit} />
                ))}
              </ul>
              {collapsible && (
                <button
                  type="button"
                  className="link-neutral block h-[18px] text-[12px] leading-[18px]"
                  aria-expanded={expanded}
                  aria-controls={listId}
                  onClick={() => setExpanded((value) => !value)}
                >
                  {expanded ? t('Show less') : t('Show more')}
                </button>
              )}
              {aggregationError && (
                <p className="text-[12px] text-muted-foreground">
                  {t('Usage could not be loaded.')}
                </p>
              )}
            </>
          )}
        </div>
      </TooltipProvider>
      <div className="flex items-center justify-between gap-3 border-t border-border bg-muted/30 px-4 py-3">
        <Link
          to="/organizations/$orgId/settings/billing"
          params={{ orgId }}
          hash="current-cycle-usage"
          className="link-neutral text-[12px]"
          {...analyticsAttrs('projects-usage-details')}
        >
          {t('View usage')}
        </Link>
        <Button
          asChild
          size="sm"
          variant="brandCta"
          className="h-8 text-[12px] font-semibold"
        >
          <Link
            to="/upgrade"
            search={{ orgId }}
            {...analyticsAttrs('projects-usage-upgrade')}
          >
            {t('Upgrade')}
          </Link>
        </Button>
      </div>
    </aside>
  )
}

/** One resource against its limit: name, share used and a bar. */
export function UsageLimitRow({ limit }: { limit: UsageLimit }) {
  const t = useT()
  const name = t(limit.name)

  return (
    <li data-usage-limit={limit.resourceId} data-status={limit.status}>
      <Tooltip>
        <TooltipTrigger asChild>
          <div
            className="space-y-1.5 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
            tabIndex={0}
          >
            <div className="flex h-[18px] items-center justify-between gap-3 text-[12px] leading-[18px]">
              <span className="min-w-0 truncate text-foreground">
                {name}
                {limit.status !== 'ok' && (
                  <span className="sr-only">
                    {' · '}
                    {limit.status === 'reached'
                      ? t('Limit reached')
                      : t('Near limit')}
                  </span>
                )}
              </span>
              <span
                className={cn(
                  'shrink-0 tabular-nums',
                  limit.status === 'ok' && 'text-muted-foreground',
                  limit.status === 'approaching' &&
                    'font-medium text-amber-600 dark:text-amber-400',
                  limit.status === 'reached' &&
                    'font-medium text-red-600 dark:text-red-400',
                )}
              >
                {formatPercentage(limit.percentage)}
              </span>
            </div>
            <Progress
              value={Math.min(100, limit.percentage)}
              aria-label={name}
              className={cn(
                'h-1.5 bg-muted',
                limit.status === 'ok' && '[&>div]:bg-foreground/60',
                limit.status === 'approaching' && '[&>div]:bg-amber-500',
                limit.status === 'reached' && '[&>div]:bg-red-500',
              )}
            />
          </div>
        </TooltipTrigger>
        <TooltipContent side="left">
          <p className="text-[12px] tabular-nums">
            {formatValue(limit.usage, limit.formatType)} /{' '}
            {formatValue(limit.limit, limit.formatType)}
          </p>
        </TooltipContent>
      </Tooltip>
    </li>
  )
}

function formatPercentage(percentage: number): string {
  if (percentage > 0 && percentage < 1) return '<1%'
  return `${Math.floor(percentage)}%`
}

function formatValue(value: number, format: BillingProjectResourceFormat) {
  if (format === 'bytes') return formatCompactBytes(value, { compact: false })
  return formatCompactCount(value, { decimals: 2 })
}

import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { analyticsAttrs, type AnalyticsActionId } from '@/lib/analytics-actions'
import type { BillingInterval } from '@/lib/billing/annual-plans'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const ACTIONS: Record<
  'pricing' | 'upgrade' | 'education',
  Record<BillingInterval, AnalyticsActionId>
> = {
  pricing: {
    annual: 'pricing-interval-annual',
    monthly: 'pricing-interval-monthly',
  },
  upgrade: {
    annual: 'upgrade-interval-annual',
    monthly: 'upgrade-interval-monthly',
  },
  education: {
    annual: 'education-interval-annual',
    monthly: 'education-interval-monthly',
  },
}

const itemClassName =
  'h-full min-w-0 cursor-pointer gap-2 rounded-full px-4 text-[13px] font-medium text-muted-foreground first:rounded-full last:rounded-full hover:bg-transparent hover:text-foreground data-[state=on]:bg-background data-[state=on]:text-foreground data-[state=on]:shadow-sm dark:data-[state=on]:bg-accent'

/**
 * Annual or monthly prices. What paying by the year saves is written on the
 * Annual side, so it reads the same whichever side is on.
 */
export function BillingIntervalToggle({
  value,
  onValueChange,
  savings,
  savingsReady = true,
  surface,
  disabled,
  className,
}: {
  value: BillingInterval
  onValueChange: (interval: BillingInterval) => void
  /** Percent saved by paying for the year. 0 says nothing. */
  savings: number
  /** False while the visitor's currency is unknown: `savings` keeps its room but does not show. */
  savingsReady?: boolean
  /** Where the toggle is, for analytics. */
  surface: keyof typeof ACTIONS
  disabled?: boolean
  className?: string
}) {
  const t = useT()
  return (
    <ToggleGroup
      type="single"
      value={value}
      // Clicking the side that is on sends an empty value: keep it on.
      onValueChange={(next) => {
        if (next) onValueChange(next as BillingInterval)
      }}
      disabled={disabled}
      aria-label={t('Billing interval')}
      className={cn(
        'h-10 rounded-full border border-border bg-muted/40 p-1',
        className,
      )}
    >
      <ToggleGroupItem
        value="annual"
        className={cn(itemClassName, 'flex-auto', savings > 0 && 'pe-1.5')}
        {...analyticsAttrs(ACTIONS[surface].annual)}
      >
        {t('Annual')}
        {savings > 0 ? (
          <span
            className={cn(
              'rounded-full bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium whitespace-nowrap text-emerald-600 tabular-nums transition-opacity duration-200 dark:text-emerald-400',
              !savingsReady && 'opacity-0',
            )}
          >
            {t('Save {percent}%').replace('{percent}', String(savings))}
          </span>
        ) : null}
      </ToggleGroupItem>
      <ToggleGroupItem
        value="monthly"
        className={cn(itemClassName, 'flex-auto')}
        {...analyticsAttrs(ACTIONS[surface].monthly)}
      >
        {t('Monthly')}
      </ToggleGroupItem>
    </ToggleGroup>
  )
}

/**
 * How the price above it is paid. Takes its line even when there is nothing
 * to say, so plans side by side stay aligned and switching moves nothing.
 */
export function BillingNote({
  annual = false,
  annualTotal,
  paid,
  className,
}: {
  /** Paid by the year, where the total shows elsewhere. */
  annual?: boolean
  /** The year's price, on an annual plan. */
  annualTotal?: string
  paid: boolean
  className?: string
}) {
  const t = useT()
  const note = annualTotal
    ? t('{price} billed annually').replace('{price}', annualTotal)
    : annual
      ? t('Billed annually')
      : paid
        ? t('Billed monthly')
        : null
  return (
    <p
      className={cn(
        'min-h-[1.125rem] text-[12px] leading-[1.125rem] text-muted-foreground',
        !note && 'hidden sm:block',
        className,
      )}
      aria-hidden={!note || undefined}
    >
      {note}
    </p>
  )
}

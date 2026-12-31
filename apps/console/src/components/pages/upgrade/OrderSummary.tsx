import { useState } from 'react'
import { CalendarSync, Gauge, Loader2, Ticket, X } from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { BillingIntervalToggle } from '@/components/global/shared/BillingIntervalToggle'
import { WarningAlert } from '@/components/global/shared/WarningAlert'
import { CouponExpirationNotice } from '@/components/pages/organizations/$orgId/billing/CouponExpirationNotice'
import { getCouponErrorMessage } from '@/components/pages/organizations/$orgId/billing/change-plan/ValidateCredit'
import {
  formatCurrency,
  formatDate,
  getCurrencySymbol,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { BusinessPurchase } from '@/components/pages/upgrade/BusinessPurchase'
import { fetchCouponAccount } from '@/lib/react-query/hooks'
import type { BillingInterval } from '@/lib/billing/annual-plans'
import {
  getEstimationDiscountLines,
  getEstimationErrorMessage,
  getEstimationLineAmount,
  getEstimationLineLabel,
  isRegionNotEligible,
  normalizeEstimationPayload,
} from '@/lib/billing/plan-estimation'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'

const DEFAULT_BUDGET_CAP_USD = 200

export type CheckoutTotals = {
  /** Charged when the plan starts; null until an estimate says. */
  dueToday: number | null
  /** Charged every month after, or every year on an annual plan. */
  recurring: number
  currency: string
}

/** What a plan estimate charges, or the catalogue price while there is none. */
export function getCheckoutTotals(
  estimation: unknown,
  planPrice: number,
  planCurrency: string,
  interval: BillingInterval,
): CheckoutTotals {
  if (!estimation) {
    return { dueToday: null, recurring: planPrice, currency: planCurrency }
  }
  const data = normalizeEstimationPayload(estimation)
  // Every item recurs: the plan, extra seats and projects, add-ons. On an
  // annual plan only the plan itself does so by the year.
  const itemsTotal = (data.items ?? []).reduce(
    (sum, item) => sum + getEstimationLineAmount(item),
    0,
  )
  return {
    dueToday: typeof data.grossAmount === 'number' ? data.grossAmount : null,
    recurring:
      typeof data.recurringCharge === 'number' && data.recurringCharge > 0
        ? data.recurringCharge
        : interval === 'annual'
          ? planPrice
          : Math.max(itemsTotal, planPrice),
    currency: data.currency ?? planCurrency,
  }
}

/** When the annual term an estimate starts renews; null on monthly plans. */
export function getAnnualRenewal(estimation: unknown): string | null {
  return normalizeEstimationPayload(estimation).termEndDate ?? null
}

/**
 * The checkout's left column: who is upgrading to what, the estimate line by
 * line, a coupon, business details, the budget cap, and the two facts worth
 * knowing before paying.
 */
export function OrderSummary({
  organizationName,
  currentPlanName,
  isCreateMode,
  nameValue,
  onNameChange,
  planName,
  cataloguePlanName,
  planPrice,
  planCurrency,
  interval,
  onIntervalChange,
  annualSavings,
  estimation,
  estimationLoading,
  estimationError,
  onRetryEstimation,
  awaitingCard,
  coupon,
  couponInUsd,
  onCouponApply,
  onCouponRemove,
  business,
  onBusinessChange,
  taxId,
  onTaxIdChange,
  gstin,
  budget,
  onBudgetChange,
  onChangePlan,
  disabled,
}: {
  organizationName?: string
  currentPlanName?: string
  isCreateMode: boolean
  nameValue: string
  onNameChange: (name: string) => void
  planName: string
  /** The plan as the API names it on an estimate: "Pro (annual)". */
  cataloguePlanName: string
  planPrice: number
  planCurrency: string
  /** What `planPrice` pays for. */
  interval: BillingInterval
  /** Omitted when the plan can only be bought one way. */
  onIntervalChange?: (interval: BillingInterval) => void
  /** Percent saved by paying for the year. */
  annualSavings: number
  estimation: unknown
  estimationLoading: boolean
  estimationError: unknown
  onRetryEstimation: () => void
  /** Creating an organization needs a card before it can be estimated. */
  awaitingCard: boolean
  coupon: Models.Coupon | null
  couponInUsd: boolean
  onCouponApply: (coupon: Models.Coupon) => void
  onCouponRemove: () => void
  business: boolean
  onBusinessChange: (business: boolean) => void
  taxId: string
  onTaxIdChange: (taxId: string) => void
  gstin: boolean
  budget: number | undefined
  onBudgetChange: (budget: number | undefined) => void
  onChangePlan: () => void
  disabled: boolean
}) {
  const t = useT()
  const data = estimation ? normalizeEstimationPayload(estimation) : null
  const currency = data?.currency ?? planCurrency
  const totals = getCheckoutTotals(
    estimation,
    planPrice,
    planCurrency,
    interval,
  )
  const annual = interval === 'annual'
  const period = annual ? t('year') : t('month')
  const renewal = annual ? getAnnualRenewal(estimation) : null
  // The API lists the plan itself first ("Pro plan"); its row is above.
  const planLine = `${cataloguePlanName} plan`.toLowerCase()
  const items = (data?.items ?? [])
    .map((item) => ({
      label: getEstimationLineLabel(item),
      amount: getEstimationLineAmount(item),
    }))
    .filter(
      (item) =>
        item.label.length > 0 && item.label.toLowerCase() !== planLine,
    )
  const discounts = data ? getEstimationDiscountLines(data) : []
  const estimating = estimationLoading && !data && !awaitingCard
  const isPaid = planPrice > 0

  return (
    <div className="flex flex-col gap-6">
      {isCreateMode ? (
        <div className="space-y-2">
          <Label htmlFor="organization-name" className="text-[13px]">
            {t('Organization name')}
          </Label>
          <Input
            id="organization-name"
            value={nameValue}
            onChange={(event) => onNameChange(event.target.value)}
            placeholder={t('My Organization')}
            maxLength={128}
            disabled={disabled}
            autoFocus
            className="h-9 text-[13px]"
          />
        </div>
      ) : (
        <div className="flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2">
            <span className="truncate text-[14px] font-medium text-foreground">
              {organizationName}
            </span>
            {currentPlanName ? (
              <span className="shrink-0 rounded border border-border px-1.5 py-px text-[10px] font-medium uppercase tracking-wide text-muted-foreground">
                {currentPlanName}
              </span>
            ) : null}
          </div>
        </div>
      )}

      <div className="rounded-lg border border-border bg-background/40">
        <div className="px-4 py-3.5">
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0">
              <p className="text-[14px] font-medium text-foreground">
                {t('{plan} plan').replace('{plan}', planName)}
              </p>
              <button
                type="button"
                onClick={onChangePlan}
                disabled={disabled}
                className="mt-0.5 cursor-pointer text-[12px] text-muted-foreground underline-offset-2 hover:text-foreground hover:underline disabled:cursor-not-allowed"
              >
                {t('Change plan')}
              </button>
            </div>
            <p className="shrink-0 text-[14px] text-foreground">
              {formatCurrency(planPrice, currency)}
              <span className="text-[12px] text-muted-foreground">
                {' '}
                / {period}
              </span>
            </p>
          </div>
          {onIntervalChange ? (
            <BillingIntervalToggle
              value={interval}
              onValueChange={onIntervalChange}
              savings={annualSavings}
              surface="upgrade"
              disabled={disabled}
              className="mt-3.5 h-9 w-full"
            />
          ) : null}
        </div>

        {isPaid ? (
          <div className="space-y-2 border-t border-border px-4 py-3.5">
            {estimating ? null : estimationError && !data ? (
              <EstimationError
                error={estimationError}
                onRetry={onRetryEstimation}
              />
            ) : (
              <>
                {items.map((item, index) => (
                  <SummaryRow
                    key={`${item.label}-${index}`}
                    label={t(item.label)}
                    value={formatCurrency(item.amount, currency)}
                  />
                ))}
                {discounts.map((line, index) => (
                  <SummaryRow
                    key={`${line.label}-${index}`}
                    label={t(line.label)}
                    value={`-${formatCurrency(line.amount, currency)}`}
                    positive
                  />
                ))}
                {awaitingCard ? (
                  <p className="text-[12px] leading-5 text-muted-foreground">
                    {t(
                      'Credits and taxes are applied when your card is added.',
                    )}
                  </p>
                ) : null}
              </>
            )}

            <CouponRow
              coupon={coupon}
              inUsd={couponInUsd}
              onApply={onCouponApply}
              onRemove={onCouponRemove}
              disabled={disabled}
            />
          </div>
        ) : null}

        <div className="flex items-end justify-between gap-4 border-t border-border px-4 py-3.5">
          <div>
            <p className="text-[14px] font-medium text-foreground">
              {t('Due today')}
            </p>
            {isPaid ? (
              <p className="mt-0.5 text-[12px] text-muted-foreground">
                {t(
                  annual
                    ? 'Then {amount} / year, plus usage beyond your plan'
                    : 'Then {amount} / month, plus usage beyond your plan',
                ).replace(
                  '{amount}',
                  formatCurrency(totals.recurring, totals.currency),
                )}
              </p>
            ) : null}
          </div>
          {/* The list price, muted, until the estimate says what is due. */}
          <p
            aria-busy={estimating}
            className={cn(
              'font-aeonik-pro text-[24px] leading-none tracking-tight transition-colors',
              estimating ? 'text-muted-foreground' : 'text-foreground',
            )}
          >
            {formatCurrency(totals.dueToday ?? planPrice, totals.currency)}
          </p>
        </div>
      </div>

      {isPaid ? (
        <>
          <BusinessPurchase
            enabled={business}
            onEnabledChange={onBusinessChange}
            taxId={taxId}
            onTaxIdChange={onTaxIdChange}
            gstin={gstin}
            disabled={disabled}
          />
          <BudgetCap
            value={budget}
            currency={currency}
            onChange={onBudgetChange}
            disabled={disabled}
          />
        </>
      ) : null}

      {isPaid ? (
        <ul className="space-y-2.5 text-[13px] leading-5 text-muted-foreground">
          <li className="flex gap-2.5">
            <CalendarSync className="mt-0.5 size-4 shrink-0" aria-hidden />
            <span>
              {annual
                ? renewal
                  ? t(
                      'Renews for another year on {date}. You can switch back to monthly any time.',
                    ).replace('{date}', formatDate(renewal))
                  : t(
                      'Renews every year. You can switch back to monthly any time.',
                    )
                : t('Renews monthly. Change or cancel your plan any time.')}
            </span>
          </li>
          <li className="flex gap-2.5">
            <Gauge className="mt-0.5 size-4 shrink-0" aria-hidden />
            <span>
              {annual
                ? t(
                    'Usage beyond the included amounts and add-ons are still billed every month.',
                  )
                : t(
                    'Usage beyond the included amounts is billed at the end of each cycle.',
                  )}
            </span>
          </li>
        </ul>
      ) : null}
    </div>
  )
}

function SummaryRow({
  label,
  value,
  positive = false,
}: {
  label: string
  value: string
  positive?: boolean
}) {
  return (
    <div className="flex items-center justify-between gap-4 text-[13px]">
      <span className="min-w-0 truncate text-muted-foreground">{label}</span>
      <span
        className={
          positive
            ? 'shrink-0 text-green-600 dark:text-green-400'
            : 'shrink-0 text-foreground'
        }
      >
        {value}
      </span>
    </div>
  )
}

function EstimationError({
  error,
  onRetry,
}: {
  error: unknown
  onRetry: () => void
}) {
  const t = useT()
  const regionNotEligible = isRegionNotEligible(error)
  return (
    <WarningAlert
      title={
        regionNotEligible
          ? t('Payment method not eligible')
          : t('Estimate unavailable')
      }
    >
      <div className="space-y-2">
        <p>{t(getEstimationErrorMessage(error))}</p>
        {regionNotEligible ? (
          <p>
            {t('Select a different payment method, or choose another plan.')}
          </p>
        ) : (
          <Button
            variant="outline"
            size="sm"
            className="h-7 text-[12px]"
            onClick={onRetry}
          >
            {t('Try again')}
          </Button>
        )}
      </div>
    </WarningAlert>
  )
}

function CouponRow({
  coupon,
  inUsd,
  onApply,
  onRemove,
  disabled,
}: {
  coupon: Models.Coupon | null
  /** The code moved the checkout from the visitor's currency to USD. */
  inUsd: boolean
  onApply: (coupon: Models.Coupon) => void
  onRemove: () => void
  disabled: boolean
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [code, setCode] = useState('')
  const [applying, setApplying] = useState(false)
  const [error, setError] = useState<string | null>(null)

  if (coupon) {
    return (
      <div className="flex items-start justify-between gap-2 pt-1">
        <div className="min-w-0 space-y-0.5">
          <div className="flex items-center gap-1.5 text-[13px] text-foreground">
            <Ticket className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="font-medium">{coupon.code}</span>
          </div>
          <CouponExpirationNotice coupon={coupon} variant="compact" />
          {inUsd ? (
            <p className="text-[12px] leading-relaxed text-muted-foreground">
              {t(
                'This code is in US dollars, so your plan is billed in US dollars.',
              )}
            </p>
          ) : null}
        </div>
        <Button
          variant="ghost"
          size="sm"
          className="h-6 w-6 shrink-0 p-0"
          onClick={onRemove}
          disabled={disabled}
          aria-label={t('Remove coupon')}
        >
          <X className="h-3.5 w-3.5" />
        </Button>
      </div>
    )
  }

  if (!open) {
    return (
      <button
        type="button"
        onClick={() => setOpen(true)}
        disabled={disabled}
        className="flex cursor-pointer items-center gap-1.5 pt-1 text-[12px] text-muted-foreground hover:text-foreground disabled:cursor-not-allowed"
        {...analyticsAttrs('upgrade-apply-coupon')}
      >
        <Ticket className="size-3.5" />
        {t('Add coupon code')}
      </button>
    )
  }

  const apply = async () => {
    const trimmed = code.trim()
    if (!trimmed) return
    setApplying(true)
    setError(null)
    try {
      const resolved = await fetchCouponAccount(trimmed)
      if (!resolved) {
        setError(t('Coupon not found. Please check the code and try again.'))
        return
      }
      onApply(resolved)
      setCode('')
      setOpen(false)
    } catch (err) {
      setError(t(getCouponErrorMessage(err)))
    } finally {
      setApplying(false)
    }
  }

  return (
    <div className="space-y-1.5 pt-1">
      <div className="flex gap-2">
        <Input
          value={code}
          onChange={(event) => setCode(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault()
              void apply()
            }
          }}
          placeholder={t('Coupon code')}
          aria-label={t('Coupon code')}
          className="h-8 text-[13px]"
          autoFocus
          disabled={applying || disabled}
        />
        <Button
          variant="outline"
          size="sm"
          className="h-8 shrink-0 text-[13px]"
          onClick={() => void apply()}
          disabled={!code.trim() || applying || disabled}
          {...analyticsAttrs('upgrade-apply-coupon-confirm')}
        >
          {applying ? <Loader2 className="size-3.5 animate-spin" /> : null}
          {t('Apply')}
        </Button>
      </div>
      {error ? (
        <p className="text-[12px] text-destructive" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  )
}

function BudgetCap({
  value,
  currency,
  onChange,
  disabled,
}: {
  value: number | undefined
  currency: string
  onChange: (budget: number | undefined) => void
  disabled: boolean
}) {
  const t = useT()
  const [enabled, setEnabled] = useState(value !== undefined)
  const [text, setText] = useState(value ? String(value) : '')

  return (
    <div className="space-y-3">
      <div className="flex items-start justify-between gap-4">
        <div>
          <Label htmlFor="budget-cap" className="text-[13px] font-medium">
            {t('Budget cap')}
          </Label>
          <p className="mt-0.5 text-[12px] leading-5 text-muted-foreground">
            {t('Stop usage charges past a monthly limit.')}
          </p>
        </div>
        <Switch
          id="budget-cap"
          checked={enabled}
          disabled={disabled}
          onCheckedChange={(checked) => {
            setEnabled(checked)
            if (!checked) {
              setText('')
              onChange(undefined)
              return
            }
            setText(String(DEFAULT_BUDGET_CAP_USD))
            onChange(DEFAULT_BUDGET_CAP_USD)
          }}
        />
      </div>
      {enabled ? (
        <div className="relative max-w-[10rem]">
          <span className="absolute start-3 top-1/2 -translate-y-1/2 text-[13px] text-muted-foreground">
            {getCurrencySymbol(currency)}
          </span>
          <Input
            aria-label={t('Monthly budget cap')}
            inputMode="numeric"
            value={text}
            disabled={disabled}
            onChange={(event) => {
              const next = event.target.value
              if ([...next].some((char) => char < '0' || char > '9')) return
              setText(next)
              const amount = Number.parseInt(next, 10)
              onChange(amount > 0 ? amount : undefined)
            }}
            className="h-8 ps-7 text-[13px]"
          />
        </div>
      ) : null}
    </div>
  )
}

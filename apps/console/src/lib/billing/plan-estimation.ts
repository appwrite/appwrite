import { AppwriteException } from '@appwrite.io/console'

/**
 * Reading a plan estimation (`/organizations/:id/plan/estimations`, or the
 * create-organization one): its line items, discounts and errors, the same
 * way on every surface that shows a price before a plan change.
 */

// The card's issuing country decides which regional plans it can buy, so retrying is futile:
// the caller has to pick a different payment method or a different plan.
export function isRegionNotEligible(error: unknown): boolean {
  return (
    error instanceof AppwriteException &&
    error.type === 'billing_plan_region_not_eligible'
  )
}

export function getEstimationErrorMessage(error: unknown): string {
  if (isRegionNotEligible(error) && error instanceof AppwriteException) {
    return error.message
  }

  if (error instanceof AppwriteException && error.code === 429) {
    return 'Too many estimation requests. Wait a moment, then try again.'
  }

  const message =
    error instanceof Error
      ? error.message
      : typeof error === 'string'
        ? error
        : 'Unknown error'

  if (message.includes('429') || /rate limit/i.test(message)) {
    return 'Too many estimation requests. Wait a moment, then try again.'
  }

  return 'Unable to load estimation. Try again in a moment.'
}

export type EstimationLineItem = {
  label?: string
  value?: number
  name?: string
  description?: string
  amount?: number
}

export type EstimationPayload = {
  items?: EstimationLineItem[]
  discounts?: EstimationLineItem[]
  amount?: number
  grossAmount?: number
  discount?: number | null
  credits?: number
  organizationCredits?: number
  recurringCharge?: number
  /** ISO 8601 period `recurringCharge` covers: `P1Y` on an annual plan. */
  recurringInterval?: string
  /** The annual term the change starts; null on monthly plans. */
  termStartDate?: string | null
  termEndDate?: string | null
  currency?: string
  budgetEnabled?: boolean
  estimation?: EstimationPayload
}

export function normalizeEstimationPayload(estimation: unknown): EstimationPayload {
  if (!estimation || typeof estimation !== 'object') {
    return {}
  }

  const data = estimation as EstimationPayload
  if (data.estimation && typeof data.estimation === 'object') {
    return data.estimation
  }

  return data
}

export function getEstimationLineLabel(item: EstimationLineItem): string {
  return item.label ?? item.name ?? item.description ?? ''
}

export function getEstimationLineAmount(item: EstimationLineItem): number {
  const amount = item.value ?? item.amount ?? 0
  return typeof amount === 'number' && Number.isFinite(amount) ? amount : 0
}

export function getEstimationDiscountLines(
  estimationData: EstimationPayload,
): Array<{ label: string; amount: number }> {
  const lines = (estimationData.discounts ?? [])
    .map((entry) => ({
      label: getEstimationLineLabel(entry),
      amount: getEstimationLineAmount(entry),
    }))
    .filter((entry) => entry.amount > 0 && entry.label.length > 0)

  const hasLabel = (pattern: RegExp) =>
    lines.some((line) => pattern.test(line.label))

  const discountScalar =
    typeof estimationData.discount === 'number' && estimationData.discount > 0
      ? estimationData.discount
      : 0
  const creditsScalar =
    typeof estimationData.credits === 'number' && estimationData.credits > 0
      ? estimationData.credits
      : 0
  const organizationCreditsScalar =
    typeof estimationData.organizationCredits === 'number' &&
    estimationData.organizationCredits > 0
      ? estimationData.organizationCredits
      : 0

  // Cloud also lists what `discount` totals, such as an unused plan balance.
  const discountListed =
    hasLabel(/discount/i) ||
    lines.some((line) => line.amount === discountScalar)
  if (discountScalar > 0 && !discountListed) {
    lines.push({ label: 'Discount', amount: discountScalar })
  }
  if (creditsScalar > 0 && !hasLabel(/credit/i)) {
    lines.push({ label: 'Credits', amount: creditsScalar })
  }
  if (
    organizationCreditsScalar > 0 &&
    !hasLabel(/organization credit/i)
  ) {
    lines.push({
      label: 'Organization credits',
      amount: organizationCreditsScalar,
    })
  }

  return lines
}

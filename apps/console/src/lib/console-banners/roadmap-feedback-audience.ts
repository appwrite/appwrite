import { resolveOrganizationCanonicalPlan } from '@/lib/utils/plan-filter'

/** How long ago an account must have signed up to be asked about the roadmap. */
export const ROADMAP_FEEDBACK_MIN_ACCOUNT_AGE_DAYS = 90

const DAY_MS = 24 * 60 * 60 * 1000

type OrganizationBillingFields = {
  $id: string
  billingPlan?: string | null
  billingPlanId?: string | null
}

/**
 * True when the account signed up at least
 * {@link ROADMAP_FEEDBACK_MIN_ACCOUNT_AGE_DAYS} days ago. An account with no
 * readable registration date is not asked.
 */
export function isRoadmapFeedbackAccountAge(
  registration: string | null | undefined,
  now: Date = new Date(),
): boolean {
  if (!registration) return false
  const registeredMs = new Date(registration).getTime()
  if (Number.isNaN(registeredMs)) return false
  return (
    now.getTime() - registeredMs >=
    ROADMAP_FEEDBACK_MIN_ACCOUNT_AGE_DAYS * DAY_MS
  )
}

/**
 * The Pro organization the feedback is filed under: the one being viewed when
 * it is on Pro, otherwise the account's first Pro organization. Undefined when
 * the account belongs to none, which keeps Free, Start, Education, Scale and
 * Enterprise customers out of the audience.
 */
export function findRoadmapFeedbackOrganizationId(
  organizations: readonly OrganizationBillingFields[] | null | undefined,
  viewedOrganizationId?: string | null,
): string | undefined {
  const pro = (organizations ?? []).filter(
    (organization) =>
      resolveOrganizationCanonicalPlan({
        billingPlan: organization.billingPlan,
        billingPlanId: organization.billingPlanId,
      }) === 'pro',
  )
  const viewed = pro.find(
    (organization) => organization.$id === viewedOrganizationId,
  )
  return (viewed ?? pro[0])?.$id
}

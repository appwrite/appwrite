/** How long ago an account must have signed up to be asked about the roadmap. */
export const ROADMAP_FEEDBACK_MIN_ACCOUNT_AGE_DAYS = 90

const DAY_MS = 24 * 60 * 60 * 1000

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
 * The organization the feedback is filed under: the one being viewed,
 * otherwise the account's first organization. Every plan is asked; undefined
 * only when the account belongs to no organization.
 */
export function findRoadmapFeedbackOrganizationId(
  organizations: readonly { $id: string }[] | null | undefined,
  viewedOrganizationId?: string | null,
): string | undefined {
  const list = organizations ?? []
  const viewed = list.find(
    (organization) => organization.$id === viewedOrganizationId,
  )
  return (viewed ?? list[0])?.$id
}

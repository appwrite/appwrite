import type { Models } from '@appwrite.io/console'
import {
  ADDON_KEY_PREMIUM_GEO_DB,
  ADDON_KEY_PREMIUM_GEO_DB_ORG,
  planSupportsAddon,
  SELF_HOSTED_PLAN_ID,
  type SupportedAddonKey,
} from '@/lib/billing/addons'
import { USAGE_ADDON_NOT_FOUND_TYPE } from '@/lib/usage/usage-history-errors'

/**
 * Whether Cloud lets a project break down or filter usage by the premium geo
 * attributes (city, ISP, ASN, connection). The API answers any other project
 * with 404 `addon_not_found`.
 *
 * - `on`: ask.
 * - `off`: don't ask; show the Premium Geo DB curtain the 404 would have shown.
 * - `pending`: the plan or the add-ons are still loading; wait.
 */
export type PremiumGeoState = 'on' | 'off' | 'pending'

/**
 * An add-on list as a query read it: the add-ons, `undefined` while it is
 * loading, `null` when it could not be read (a member without `billing.read`
 * cannot list the organization's add-ons).
 */
export type AddonsRead = Models.Addon[] | null | undefined

function addonState(
  plan: unknown,
  addons: AddonsRead,
  key: SupportedAddonKey,
): PremiumGeoState {
  if (!planSupportsAddon(plan, key)) return 'off'
  if (addons === undefined) return 'pending'
  // Unreadable counts as on: what the Console did before it checked.
  if (addons === null) return 'on'
  return addons.some(
    (addon) =>
      addon.key === key &&
      addon.status === 'active' &&
      addon.currentValue !== 0,
  )
    ? 'on'
    : 'off'
}

/**
 * Mirrors Cloud's `usePremiumGeoResolver`: on when the plan sells the
 * project's add-on and the project has it on, or the plan sells the
 * organization's add-on and the organization has it on. For Cloud projects
 * only: there, the self-hosted plan stands for one that could not be read.
 */
export function premiumGeoState(
  plan: unknown,
  projectAddons: AddonsRead,
  organizationAddons: AddonsRead,
): PremiumGeoState {
  if (!plan) return 'pending'
  // Unreadable counts as on, as for the add-ons: the API refuses the rest.
  if ((plan as { $id?: unknown }).$id === SELF_HOSTED_PLAN_ID) return 'on'
  const states = [
    addonState(plan, projectAddons, ADDON_KEY_PREMIUM_GEO_DB),
    addonState(plan, organizationAddons, ADDON_KEY_PREMIUM_GEO_DB_ORG),
  ]
  if (states.includes('on')) return 'on'
  return states.includes('pending') ? 'pending' : 'off'
}

/**
 * Stands in for the API's 404 `addon_not_found` on a premium geo breakdown the
 * Console did not send, so the cards show the same Premium Geo DB curtain
 * (`isUsageAddonNotFoundError` matches its `type`).
 */
export class PremiumGeoRequiredError extends Error {
  readonly type = USAGE_ADDON_NOT_FOUND_TYPE

  constructor() {
    super('The premium geo DB addon is required for this breakdown.')
    this.name = 'PremiumGeoRequiredError'
  }
}

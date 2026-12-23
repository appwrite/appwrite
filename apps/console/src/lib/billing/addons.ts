import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export const ADDON_KEY_PREMIUM_GEO_DB = 'premiumGeoDB'
/** Premium Geo DB for every project in an organization, an organization add-on. */
export const ADDON_KEY_PREMIUM_GEO_DB_ORG = 'premiumGeoDBOrg'
export const ADDON_KEY_BAA = 'baa'
/** Single sign-on for the teams in a project, a project add-on. */
export const ADDON_KEY_SSO = 'sso'
/**
 * Single sign-on for the organization itself, into the Console: an
 * organization add-on. It does not cover the projects' `sso` add-on.
 */
export const ADDON_KEY_SSO_ORG = 'ssoOrg'
/** DNSSEC for one domain, a yearly add-on of the domain. */
export const ADDON_KEY_DOMAIN_PROTECTION = 'domainProtection'

/**
 * The add-ons a plan's `supportedAddons` names. The pinned Console SDK does not
 * know `sso`, `ssoOrg` and `domainProtection` yet.
 */
export type SupportedAddonKey =
  | keyof Models.BillingPlanSupportedAddons
  | typeof ADDON_KEY_SSO
  | typeof ADDON_KEY_SSO_ORG
  | typeof ADDON_KEY_DOMAIN_PROTECTION

/**
 * `$id` of the plan of a self-hosted installation. `fetchOrganizationPlan` also
 * answers with that plan when Cloud's could not be read, so on Cloud it means
 * the plan is unknown, not that it sells no add-ons.
 */
export const SELF_HOSTED_PLAN_ID = 'self-hosted'

/** Whether `plan` sells the add-on `key`, as its `supportedAddons` says. */
export function planSupportsAddon(
  plan: unknown,
  key: SupportedAddonKey,
): boolean {
  const supported = (plan as { supportedAddons?: unknown } | null | undefined)
    ?.supportedAddons
  return (
    !!supported &&
    typeof supported === 'object' &&
    (supported as Record<string, unknown>)[key] === true
  )
}

export function isPaymentAuthentication(
  result: unknown,
): result is Models.PaymentAuthentication {
  return (
    !!result &&
    typeof result === 'object' &&
    'clientSecret' in result &&
    typeof result.clientSecret === 'string'
  )
}

export function findActiveOrPendingAddon(
  addons: Models.Addon[] | undefined,
  key: string,
): Models.Addon | undefined {
  return addons?.find(
    (addon) =>
      addon.key === key &&
      (addon.status === 'active' || addon.status === 'pending'),
  )
}

export function isAddonScheduledForRemoval(
  addon: Models.Addon | undefined,
): boolean {
  return !!addon && addon.status === 'active' && addon.nextValue === 0
}

export function hasUpgradeablePlanWithAddon(
  currentPlan: Models.BillingPlan | null | undefined,
  plans: Record<string, Models.BillingPlan>,
  addonKey: SupportedAddonKey,
): boolean {
  if (!currentPlan) return false
  for (const plan of Object.values(plans)) {
    if (plan.order > currentPlan.order && planSupportsAddon(plan, addonKey)) {
      return true
    }
  }
  return false
}

export function getAddonConfirmSearchParams(search: string): {
  type: string | null
  addonId: string | null
} {
  const params = new URLSearchParams(search)
  return {
    type: params.get('type'),
    addonId: params.get('addonId'),
  }
}

/**
 * Resolve the Stripe payment method id (`pm_…`) for Stripe.js.
 * Organization.paymentMethodId is an Appwrite document id and must not be
 * passed to confirmCardPayment.
 */
export async function resolveStripeProviderMethodId(params: {
  organizationId: string
  paymentMethodId: string | null | undefined
}): Promise<string | undefined> {
  const { organizationId, paymentMethodId } = params
  if (!organizationId || !paymentMethodId) return undefined

  const method = await sdk.forConsole.organizations.getPaymentMethod({
    organizationId,
    paymentMethodId,
  })
  return method.providerMethodId || undefined
}

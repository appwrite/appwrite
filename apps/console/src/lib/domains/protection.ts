import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

/**
 * Domain Protection, the add-on of one domain that DNSSEC is a part of. It is
 * paid until the domain expires, then every year with the domain's renewal.
 */
export type DomainAddonPrice = {
  addonKey: string
  name: string
  yearlyPrice: number
  proratedAmount: number
  currency: string
}

// The pinned Console SDK predates these; drop them for `domains.listAddons`,
// `getProtectionAddonPrice`, `createProtectionAddon`, `confirmAddonPayment` and
// `deleteAddon` once a release carries them.
async function call<T>(
  method: 'get' | 'post' | 'delete',
  domainId: string,
  path = '',
): Promise<T> {
  const { client } = sdk.forConsole.domains
  return await client.call(
    method,
    new URL(
      `${client.config.endpoint}/domains/${encodeURIComponent(domainId)}/addons${path}`,
    ),
    { 'content-type': 'application/json' },
  )
}

export function listDomainAddons(domainId: string) {
  return call<Models.AddonList>('get', domainId)
}

export function getDomainProtectionPrice(domainId: string) {
  return call<DomainAddonPrice>('get', domainId, '/protection/price')
}

export function createDomainProtection(domainId: string) {
  return call<Models.Addon | Models.PaymentAuthentication>(
    'post',
    domainId,
    '/protection',
  )
}

export function confirmDomainAddonPayment(domainId: string, addonId: string) {
  return call<Models.Addon>(
    'post',
    domainId,
    `/${encodeURIComponent(addonId)}/confirmations`,
  )
}

export function deleteDomainAddon(domainId: string, addonId: string) {
  return call<unknown>('delete', domainId, `/${encodeURIComponent(addonId)}`)
}

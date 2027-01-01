import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export function updateDomainDnssec(
  domainId: string,
  enabled: boolean,
): Promise<Models.Domain> {
  return sdk.forConsole.domains.updateDnssec({ domainId, enabled })
}

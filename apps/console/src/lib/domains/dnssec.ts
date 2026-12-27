import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

/** Where a domain is in turning DNSSEC on or off. Null when it is off. */
export type DomainDnssec = 'enabling' | 'submitted' | 'active' | 'disabling'

// The pinned Console SDK predates these; drop this file for the generated type
// and `domains.updateDnssec` once a release carries them.
export type DnssecDomain = Models.Domain & {
  dnssec?: DomainDnssec | null
}

export async function updateDomainDnssec(
  domainId: string,
  enabled: boolean,
): Promise<DnssecDomain> {
  const { client } = sdk.forConsole.domains
  return await client.call(
    'patch',
    new URL(
      `${client.config.endpoint}/domains/${encodeURIComponent(domainId)}/dnssec`,
    ),
    { 'content-type': 'application/json' },
    { enabled },
  )
}

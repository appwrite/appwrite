import type { Models } from '@appwrite.io/console'
import { DomainTransferStatusEnum } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { isPendingDomainTransferStatus } from '@/lib/domains/transfer-status'

/** Who serves the DNS of a domain that was transferred in. */
export type DomainDelegation =
  | 'external'
  | 'pending'
  | 'review'
  | 'switched'
  | 'failed'

export type DnsProviderChoice = 'appwrite' | 'external'

// The pinned Console SDK predates these; drop this file's types and request for
// the generated ones once a release carries `domains.updateDelegation`.
export type TransferredDomain = Models.Domain & {
  delegation?: DomainDelegation | null
}
export type ReviewedDnsRecord = Models.DnsRecord & {
  review?: 'provider' | 'missing' | null
}

export async function updateDomainDelegation(
  domainId: string,
  provider: DnsProviderChoice,
): Promise<TransferredDomain> {
  const client = sdk.forConsole.client
  return await client.call(
    'patch',
    new URL(
      `${client.config.endpoint}/domains/${encodeURIComponent(domainId)}/delegation`,
    ),
    { 'content-type': 'application/json' },
    { provider },
  )
}

export type DelegationState =
  | 'transferring'
  | 'copying'
  | 'scheduled'
  | 'review'
  | 'unconfirmed'
  | 'empty'
  | 'external'
  | 'held'
  | 'heldEmpty'
  | 'switching'
  | 'switchFailed'
  | 'switchedReview'
  | 'kept'
  | 'transferFailed'

/**
 * Where a transferred domain's DNS stands, or null when there is nothing to
 * tell. `records` is null while the records are loading.
 */
export function getDelegationState(
  domain: TransferredDomain | null | undefined,
  records: { total: number; flagged: number } | null,
): DelegationState | null {
  if (!domain) return null
  const { delegation, transferStatus } = domain
  const status = String(transferStatus ?? '')

  if (
    status === DomainTransferStatusEnum.Cancelled ||
    status === DomainTransferStatusEnum.NotTransferrable
  ) {
    return 'transferFailed'
  }

  if (isPendingDomainTransferStatus(status)) {
    // An API that doesn't know delegations yet
    if (delegation === undefined) return 'transferring'
    if (delegation === null) return 'copying'
    if (delegation === 'external') return 'external'
    if (delegation !== 'review') return 'scheduled'
    if (!records) return null
    if (records.total === 0) return 'empty'
    return records.flagged > 0 ? 'review' : 'unconfirmed'
  }

  switch (delegation) {
    case 'external':
      return 'kept'
    case 'pending':
      return 'switching'
    case 'failed':
      return 'switchFailed'
    case 'review':
      if (!records) return null
      return records.total === 0 ? 'heldEmpty' : 'held'
    case 'switched':
      return records && records.flagged > 0 ? 'switchedReview' : null
    default:
      return null
  }
}

/** The worker is about to change the domain, so the page should look again soon. */
export function isDelegationSettling(
  domain: TransferredDomain | null | undefined,
): boolean {
  if (!domain) return false
  return isPendingDomainTransferStatus(domain.transferStatus)
    ? domain.delegation === null
    : domain.delegation === 'pending'
}

// Hosts that forward URLs or email, and only for domains using that provider's DNS.
const FORWARDING_HOSTS = [
  'uixie.porkbun.com',
  'pixie.porkbun.com',
  'fwd1.porkbun.com',
  'fwd2.porkbun.com',
  'eforward1.registrar-servers.com',
  'eforward2.registrar-servers.com',
  'eforward3.registrar-servers.com',
  'eforward4.registrar-servers.com',
  'eforward5.registrar-servers.com',
]

/** Whether a record points at a DNS provider's own forwarding, which stops once the DNS moves. */
export function isProviderForwarding(
  record: Pick<Models.DnsRecord, 'type' | 'value'>,
): boolean {
  const value = record.value.toLowerCase()
  return (
    ['ALIAS', 'CNAME', 'MX'].includes(record.type) &&
    FORWARDING_HOSTS.includes(value.endsWith('.') ? value.slice(0, -1) : value)
  )
}

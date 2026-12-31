import type { Models } from '@appwrite.io/console'
import { DomainDelegation, DomainTransferStatusEnum } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { isPendingDomainTransferStatus } from '@/lib/domains/transfer-status'

export type DnsProviderChoice = 'appwrite' | 'external'

export function updateDomainDelegation(
  domainId: string,
  provider: DnsProviderChoice,
): Promise<Models.Domain> {
  return sdk.forConsole.domains.updateDelegation({ domainId, provider })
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
  domain: Models.Domain | null | undefined,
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
    if (delegation === DomainDelegation.External) return 'external'
    if (delegation !== DomainDelegation.Review) return 'scheduled'
    if (!records) return null
    if (records.total === 0) return 'empty'
    return records.flagged > 0 ? 'review' : 'unconfirmed'
  }

  switch (delegation) {
    case DomainDelegation.External:
      return 'kept'
    case DomainDelegation.Pending:
      return 'switching'
    case DomainDelegation.Failed:
      return 'switchFailed'
    case DomainDelegation.Review:
      if (!records) return null
      return records.total === 0 ? 'heldEmpty' : 'held'
    case DomainDelegation.Switched:
      return records && records.flagged > 0 ? 'switchedReview' : null
    default:
      return null
  }
}

/** The worker is about to change the domain, so the page should look again soon. */
export function isDelegationSettling(
  domain: Models.Domain | null | undefined,
): boolean {
  if (!domain) return false
  return isPendingDomainTransferStatus(domain.transferStatus)
    ? domain.delegation === null
    : domain.delegation === DomainDelegation.Pending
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

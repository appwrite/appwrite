import { ExternalLink } from 'lucide-react'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useT } from '@/lib/i18n/translate'
import { useOrganizationById } from '@/lib/react-query/hooks/organizations'
import {
  getApexDomain,
  getClaimRecord,
  type DomainClaimReason,
} from '@/lib/utils/proxy-domains'
import {
  DNS_PROVIDERS_LINK,
  DnsRecordsTable,
  DomainVerificationAlert,
  type DomainVerificationError,
} from './VerifyDomainContent'

interface ClaimDomainContentProps {
  domain: string
  projectId: string
  /** The project's organization, which claims the apex another one holds. */
  organizationId?: string
  /** The server's answer, shown when the organization has no claim value. */
  message?: string
  verificationError?: DomainVerificationError | null
  /**
   * Why the record is needed: the domain already points to Appwrite, another
   * project holds it, another organization manages its DNS, or another
   * organization holds its apex
   */
  reason?: DomainClaimReason
}

/** The record that moves an apex another organization holds to this one. */
function ApexRecord({
  apex,
  organizationId,
  message,
}: {
  apex: string
  organizationId?: string
  message?: string
}) {
  const { organization, isLoading } = useOrganizationById(organizationId)
  if (isLoading) return null
  if (!organization?.domainClaim) {
    return <p className="text-[13px] break-words">{message}</p>
  }
  return (
    <div className="overflow-x-auto">
      <DnsRecordsTable
        records={[getClaimRecord(apex, organization.domainClaim)]}
        showTtl={true}
        fullValues
      />
    </div>
  )
}

/**
 * Ownership step for a rule create that was refused: the domain already
 * points to Appwrite, is used by another project, or is in DNS another
 * organization manages, so the project proves it may use it with a TXT record
 * before the create is sent again.
 */
export function ClaimDomainContent({
  domain,
  projectId,
  organizationId,
  message,
  verificationError,
  reason = 'pointed',
}: ClaimDomainContentProps) {
  const t = useT()
  const apex = reason === 'apex' ? getApexDomain(domain) : null

  return (
    <div className="space-y-6">
      <DomainVerificationAlert error={verificationError} />
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Verification')}
          </h3>
          <p className="text-[13px] text-muted-foreground font-mono mt-2">
            {apex ?? domain}
          </p>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 space-y-3">
          <p className="text-[13px] text-muted-foreground">
            {reason === 'apex'
              ? t(
                  'This domain is linked to another organization. Add this TXT record at your DNS provider, then verify to move it to this organization. You can remove the record after.',
                )
              : reason === 'organization'
                ? t(
                    "This domain's DNS is managed by another organization. Add this TXT record to that domain's DNS, or ask that organization's owners to add it, then verify. The domain stays in that organization.",
                  )
                : reason === 'held'
                  ? t(
                      'This domain is used by another project. Add this TXT record to prove it is yours, then verify to move it here.',
                    )
                  : t(
                      'This domain already points to Appwrite. Add this TXT record to prove it is yours, then verify.',
                    )}
          </p>
          {apex ? (
            <ApexRecord
              apex={apex}
              organizationId={organizationId}
              message={message}
            />
          ) : (
            <DnsRecordsTable
              records={[getClaimRecord(domain, projectId)]}
              showTtl={true}
            />
          )}
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <p className="text-[13px] text-muted-foreground">
            {t(
              'A list of domain providers and their DNS settings is available',
            )}{' '}
            <DocsRouteLink
              className="inline-flex items-center gap-0.5 font-medium text-foreground underline hover:no-underline"
              href={DNS_PROVIDERS_LINK}
            >
              {t('here')}
              <ExternalLink className="h-3 w-3 shrink-0" />
            </DocsRouteLink>
            .
          </p>
        </div>
      </div>
    </div>
  )
}

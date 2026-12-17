/**
 * Status Badge Utilities
 *
 * Provides standardized colors and variants for status badges across the application.
 * All status badges should use these utilities for consistency.
 */

import type { Models } from '@appwrite.io/console'
import type { CanonicalPlanId } from '@/lib/utils/plan-filter'
import { getRecordName, isOwnershipPending } from '@/lib/utils/proxy-domains'

/**
 * Status types for general use cases
 */
export type StatusType =
  | 'success'
  | 'warning'
  | 'error'
  | 'info'
  | 'pending'
  | 'processing'
  | 'active'
  | 'inactive'
  | 'completed'
  | 'failed'
  | 'verified'
  | 'unverified'

/**
 * Get status badge variant for Badge component
 * Maps status types to Badge component variants
 */
export function getStatusVariant(
  status: StatusType,
): 'default' | 'secondary' | 'destructive' | 'outline' {
  switch (status) {
    case 'success':
    case 'active':
    case 'completed':
    case 'verified':
      return 'default'
    case 'error':
    case 'failed':
    case 'unverified':
      return 'destructive'
    case 'warning':
    case 'pending':
      return 'secondary'
    case 'processing':
    case 'info':
    case 'inactive':
    default:
      return 'secondary'
  }
}

/**
 * Get status badge color classes for custom styling
 * Returns Tailwind CSS classes for consistent status colors
 */
export function getStatusColor(status: StatusType): string {
  switch (status) {
    case 'success':
    case 'active':
    case 'completed':
    case 'verified':
      return 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400'
    case 'error':
    case 'failed':
    case 'unverified':
      return 'bg-red-500/10 text-red-600 dark:text-red-400'
    case 'warning':
    case 'pending':
      return 'bg-amber-500/10 text-amber-600 dark:text-amber-400'
    case 'processing':
      return 'bg-blue-500/10 text-blue-600 dark:text-blue-400'
    case 'info':
      return 'bg-slate-500/10 text-slate-600 dark:text-slate-400'
    case 'inactive':
    default:
      return 'bg-muted text-muted-foreground'
  }
}

/**
 * Invoice status types
 */
export type InvoiceStatus =
  | 'paid'
  | 'pending'
  | 'due'
  | 'overdue'
  | 'failed'
  | 'cancelled'
  | 'abandoned'
  | 'requires_authentication'
  | 'processing'
  | 'refunded'
  | 'disputed'

/**
 * Map billing API invoice status strings to UI statuses.
 * Unknown values stay pending so we do not invent a terminal state.
 */
export function mapInvoiceApiStatus(
  apiStatus: string | null | undefined,
): InvoiceStatus {
  switch (apiStatus?.toLowerCase() || '') {
    case 'succeeded':
    case 'paid':
      return 'paid'
    case 'requires_authentication':
    case 'requires_action':
      return 'requires_authentication'
    case 'failed':
      return 'failed'
    case 'cancelled':
    case 'canceled':
      return 'cancelled'
    case 'abandoned':
      return 'abandoned'
    case 'due':
      return 'due'
    case 'overdue':
      return 'overdue'
    case 'processing':
      return 'processing'
    case 'refunded':
      return 'refunded'
    case 'disputed':
      return 'disputed'
    case 'pending':
    default:
      return 'pending'
  }
}

/**
 * Get invoice status badge color classes
 */
export function getInvoiceStatusColor(status: InvoiceStatus): string {
  switch (status) {
    case 'paid':
      return 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400'
    case 'pending':
    case 'due':
    case 'requires_authentication':
      return 'bg-amber-500/10 text-amber-600 dark:text-amber-400'
    case 'overdue':
    case 'failed':
    case 'disputed':
      return 'bg-red-500/10 text-red-600 dark:text-red-400'
    case 'cancelled':
    case 'abandoned':
    case 'processing':
    case 'refunded':
      return 'bg-muted text-muted-foreground'
    default:
      return 'bg-muted text-muted-foreground'
  }
}

/** Status-style `Badge` variant for invoice rows (matches `badge.tsx` tinted status variants). */
export type InvoiceStatusBadgeVariant = 'success' | 'warning' | 'error' | 'info'

/**
 * Map invoice status to a status-style Badge variant (prefer over raw Tailwind on spans).
 */
export function getInvoiceStatusBadgeVariant(
  status: InvoiceStatus,
): InvoiceStatusBadgeVariant {
  switch (status) {
    case 'paid':
      return 'success'
    case 'pending':
    case 'due':
    case 'requires_authentication':
      return 'warning'
    case 'overdue':
    case 'failed':
    case 'disputed':
      return 'error'
    case 'cancelled':
    case 'abandoned':
    case 'processing':
    case 'refunded':
      return 'info'
    default:
      return 'info'
  }
}

/**
 * Plan types for organizations (alias of canonical billing plan ids)
 */
export type PlanType = CanonicalPlanId

/**
 * Get plan badge color classes
 */
export function getPlanBadgeColor(plan: PlanType): string {
  switch (plan) {
    case 'custom':
      return 'bg-purple-500/10 text-purple-600 dark:text-purple-300'
    case 'core':
      return 'bg-blue-500/10 text-blue-700 dark:text-blue-300'
    case 'pro':
    case 'education':
      return 'bg-emerald-500/10 text-emerald-900 dark:text-emerald-300'
    case 'start':
      return 'bg-orange-500/10 text-orange-700 dark:text-orange-300'
    case 'free':
    default:
      return 'bg-muted text-muted-foreground'
  }
}

/**
 * Usage status types
 */
export type UsageStatus = 'normal' | 'warning' | 'critical'

/**
 * Get usage status badge color classes
 */
export function getUsageStatusColor(status: UsageStatus): string {
  switch (status) {
    case 'normal':
      return 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400'
    case 'warning':
      return 'bg-amber-500/10 text-amber-600 dark:text-amber-400'
    case 'critical':
      return 'bg-red-500/10 text-red-600 dark:text-red-400'
    default:
      return 'bg-muted text-muted-foreground'
  }
}

/**
 * Backup status types
 */
export type BackupStatus =
  | 'pending'
  | 'completed'
  | 'processing'
  | 'failed'
  | 'uploading'
  | 'downloading'

/**
 * Get backup status badge variant
 */
export function getBackupStatusVariant(
  status: BackupStatus,
): 'default' | 'secondary' | 'destructive' {
  switch (status) {
    case 'completed':
      return 'default'
    case 'failed':
      return 'destructive'
    case 'pending':
    case 'processing':
    case 'uploading':
    case 'downloading':
    default:
      return 'secondary'
  }
}

/**
 * Migration status types
 */
export type MigrationStatus = 'completed' | 'processing' | 'failed' | 'pending'

/**
 * Get migration status badge variant
 */
export function getMigrationStatusVariant(
  status: MigrationStatus,
): 'default' | 'secondary' | 'destructive' {
  switch (status) {
    case 'completed':
      return 'default'
    case 'failed':
      return 'destructive'
    case 'processing':
    case 'pending':
    default:
      return 'secondary'
  }
}

/**
 * How long after a domain is added Appwrite keeps checking its DNS on its own.
 */
const DOMAIN_VERIFICATION_WINDOW_MS = 3 * 24 * 60 * 60 * 1000

/**
 * Whether a rule's DNS check has not passed yet. The API reports it as
 * 'unverified' with no certificate, and realtime keeps the stored 'created'.
 * An older server omits certificateStatus, so only an empty string counts.
 */
export function isDnsUnverified(rule: {
  status: string
  certificateStatus?: string
}): boolean {
  return (
    rule.status === 'created' ||
    (rule.status === 'unverified' && rule.certificateStatus === '')
  )
}

/**
 * Whether Appwrite is still checking a rule's DNS on its own: the check has not
 * passed and the domain was added less than 3 days ago.
 */
export function isWaitingForDns(
  rule: { status: string; certificateStatus?: string; $createdAt?: string },
  now: Date = new Date(),
): boolean {
  if (!isDnsUnverified(rule) || !rule.$createdAt) return false
  const createdAt = new Date(rule.$createdAt).getTime()
  return (
    !Number.isNaN(createdAt) &&
    now.getTime() - createdAt < DOMAIN_VERIFICATION_WINDOW_MS
  )
}

/**
 * The regions that do not see a record yet, when other regions already do.
 * Empty when the regions agree, the record is not set anywhere, the only
 * regions without it failed their lookup, or the server reports no regions.
 */
export function getLaggingRegions(
  check: Pick<Models.ProxyRuleRecord, 'regions'>,
): NonNullable<Models.ProxyRuleRecord['regions']> {
  const regions = check.regions ?? []
  // A region whose lookup failed says nothing about the record, so it is not behind
  const lagging = regions.filter(
    (region) => region.status === 'missing' || region.status === 'mismatch',
  )
  return lagging.length > 0 &&
    regions.some((region) => region.status === 'verified')
    ? lagging
    : []
}

/**
 * Whether the last DNS check of a domain found a record with the wrong value:
 * a CAA record that blocks the certificate, or no pointing record verified
 * while one points elsewhere or sits at the wrong name ('misplaced': the full
 * domain entered as the host). A subdomain points with its CNAME. An apex
 * points with an ALIAS, which the A and AAAA checks verify, as they do for a
 * domain with no CNAME check. A record some regions already see is not wrong,
 * it is still propagating.
 */
export function hasWrongDnsRecord(
  domain: string,
  records: Pick<Models.ProxyRuleRecord, 'type' | 'status' | 'regions'>[],
): boolean {
  if (
    records.some(
      (r) =>
        r.type === 'CAA' &&
        r.status === 'mismatch' &&
        getLaggingRegions(r).length === 0,
    )
  )
    return true
  const pointingTypes = ['CNAME', 'A', 'AAAA']
  if (
    records.some(
      (r) => pointingTypes.includes(r.type) && r.status === 'verified',
    )
  )
    return false
  const cname =
    getRecordName(domain) !== '@' && records.some((r) => r.type === 'CNAME')
  // An A or AAAA record where a subdomain's CNAME is missing answers in its
  // place, such as a provider's URL redirect, so it is never just propagating.
  if (
    cname &&
    records.some(
      (r) =>
        r.type === 'CNAME' &&
        r.status === 'missing' &&
        getLaggingRegions(r).length === 0,
    ) &&
    records.some(
      (r) =>
        (r.type === 'A' || r.type === 'AAAA') &&
        r.status === 'mismatch' &&
        getLaggingRegions(r).length === 0,
    )
  )
    return true
  return records.some(
    (r) =>
      (cname ? r.type === 'CNAME' : r.type === 'A' || r.type === 'AAAA') &&
      (r.status === 'mismatch' || r.status === 'misplaced') &&
      getLaggingRegions(r).length === 0,
  )
}

/**
 * Whether the pointing record of a domain is still propagating: some regions
 * see it and others do not yet, and no pointing record is verified. The
 * pointing record is chosen as in hasWrongDnsRecord.
 */
export function isDnsPropagating(
  domain: string,
  records: Pick<Models.ProxyRuleRecord, 'type' | 'status' | 'regions'>[],
): boolean {
  const pointingTypes = ['CNAME', 'A', 'AAAA']
  if (
    records.some(
      (r) => pointingTypes.includes(r.type) && r.status === 'verified',
    )
  )
    return false
  const cname =
    getRecordName(domain) !== '@' && records.some((r) => r.type === 'CNAME')
  return records.some(
    (r) =>
      (cname ? r.type === 'CNAME' : r.type === 'A' || r.type === 'AAAA') &&
      getLaggingRegions(r).length > 0,
  )
}

/**
 * Domain status types
 */
export type DomainStatus = 'verified' | 'verifying' | 'unverified' | 'created'

/** Status-style badge variant per AGENTS.md */
export type DomainStatusBadgeVariant = 'success' | 'processing' | 'error'

/**
 * Get domain status badge variant (status-style: success, processing, error)
 */
export function getDomainStatusVariant(
  status: DomainStatus,
): DomainStatusBadgeVariant | null {
  switch (status) {
    case 'verified':
      return null
    case 'verifying':
      return 'processing'
    case 'unverified':
    case 'created':
      return 'error'
    default:
      return 'processing'
  }
}

/**
 * Get domain status badge config for rendering
 */
export function getDomainStatusBadgeConfig(status: string): {
  variant: DomainStatusBadgeVariant | 'success'
  label: string
} {
  switch (status) {
    case 'verified':
      return { variant: 'success', label: 'Active' }
    case 'verifying':
      return { variant: 'processing', label: 'Generating certificate' }
    case 'created':
      return { variant: 'error', label: 'Verification failed' }
    case 'unverified':
      return { variant: 'error', label: 'Certificate generation failed' }
    default:
      return { variant: 'processing', label: status }
  }
}

/**
 * Get proxy rule status badge config for rendering. A certificate that failed
 * because it waits on a DNS record shows as blocked. A rule whose DNS check has
 * not passed waits for DNS while Appwrite keeps checking it, and shows as a
 * failed verification once those checks stop. A verified rule shows its
 * certificate only when the developer has to act on it: the renewal failed,
 * is blocked on a DNS record, or the certificate expired. A healthy
 * certificate keeps the plain Active badge, and so does a rule from a
 * server that reports no certificate state.
 */
export function getRuleStatusBadgeConfig(
  rule: {
    status: string
    expireAt?: string
    certificateStatus?: string
    logs?: string
    $createdAt?: string
    domain?: string
    /** The stored DNS checks, see ProxyRuleRecord */
    records?:
      | (Pick<Models.ProxyRuleRecord, 'type' | 'status' | 'regions'> &
          Partial<Pick<Models.ProxyRuleRecord, 'required'>>)[]
      | null
  },
  now: Date = new Date(),
): {
  variant: DomainStatusBadgeVariant | 'success' | 'warning'
  label: string
  /** What to do about the certificate, for the badge tooltip */
  hint?: string
  /** When a certificate whose renewal is stuck expires */
  expireAt?: Date
} {
  const config = getDomainStatusBadgeConfig(rule.status)
  if (rule.status === 'unverified' && rule.certificateStatus === 'blocked') {
    return {
      variant: 'warning',
      label: 'Certificate blocked',
      hint: 'The certificate is waiting on a DNS record. Add the record shown in View logs, then Retry.',
    }
  }
  // Retry is not offered while the rule is still verifying. A retry clears
  // the logs but not the certificate status, so only logs mean blocked now.
  if (
    rule.status === 'verifying' &&
    rule.certificateStatus === 'blocked' &&
    !!rule.logs?.length
  ) {
    return {
      variant: 'warning',
      label: 'Certificate blocked',
      hint: 'The certificate is waiting on a DNS record. Add the record shown in View logs.',
    }
  }
  if (isDnsUnverified(rule) && isOwnershipPending(rule)) {
    return {
      variant: 'error',
      label: 'Action needed',
      hint: isWaitingForDns(rule, now)
        ? 'Another project tried to add this domain. Open Records to see the TXT record that proves it is yours.'
        : 'Another project tried to add this domain. Open Records to see the TXT record that proves it is yours, then verify again.',
    }
  }
  // Not an error while Appwrite still checks the DNS on its own.
  if (isWaitingForDns(rule, now)) {
    if (hasWrongDnsRecord(rule.domain ?? '', rule.records ?? [])) {
      return {
        variant: 'error',
        label: 'Action needed',
        hint: 'A DNS record has the wrong value or name. Open Records to see which one and what to change it to.',
      }
    }
    if (isDnsPropagating(rule.domain ?? '', rule.records ?? [])) {
      return {
        variant: 'warning',
        label: 'Propagating',
        hint: "Some regions don't see your new record yet. Appwrite keeps checking, and you don't need to change anything.",
      }
    }
    return {
      variant: 'warning',
      label: 'Waiting for DNS',
      hint: 'Appwrite checks the DNS records every few minutes for 3 days after the domain is added. Use Check now to look again right away.',
    }
  }
  if (isDnsUnverified(rule)) {
    return {
      variant: 'error',
      label: 'Verification failed',
      hint: 'Appwrite stopped checking 3 days after the domain was added. Fix the DNS records, then Retry.',
    }
  }
  if (rule.status !== 'verified') return config

  const parsed = rule.expireAt ? new Date(rule.expireAt) : undefined
  const expireAt =
    parsed && !Number.isNaN(parsed.getTime()) ? parsed : undefined

  if (expireAt && expireAt.getTime() < now.getTime()) {
    return {
      variant: 'error',
      label: 'Certificate expired',
      hint: "This certificate has expired. Check that the domain's DNS still points to Appwrite.",
    }
  }
  if (rule.certificateStatus === 'failed') {
    return {
      variant: 'error',
      label: 'Renewal failed',
      hint: "View logs for details. Check that the domain's DNS still points to Appwrite.",
      ...(expireAt && { expireAt }),
    }
  }
  if (rule.certificateStatus === 'blocked') {
    return {
      variant: 'warning',
      label: 'Renewal blocked',
      hint: 'Renewal is waiting on a DNS record. View logs to see which record to add.',
      ...(expireAt && { expireAt }),
    }
  }

  return config
}

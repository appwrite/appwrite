import {
  BlockMode,
  BlockResourceType,
  CreditStatus,
  PlanEffective,
  PlatformResourceType,
  ProjectResourceType,
  ThreatResourceType,
  ThreatStatus,
} from '@appwrite.io/console'

function title(value: string) {
  return value.charAt(0).toUpperCase() + value.slice(1).replace(/-/g, ' ')
}

function options<T extends string>(values: T[], labels: Partial<Record<T, string>> = {}) {
  return values.map((value) => ({ value, label: labels[value] ?? title(value) }))
}

export const BLOCK_RESOURCE_TYPES = options(Object.values(BlockResourceType), {
  [BlockResourceType.Projects]: 'Project (whole)',
})

export const BLOCK_MODES = options(Object.values(BlockMode), {
  [BlockMode.Full]: 'Full: no reads or writes',
  [BlockMode.Readonly]: 'Read-only: reads only (databases)',
})

export const THREAT_RESOURCE_TYPES = options(Object.values(ThreatResourceType), {
  [ThreatResourceType.Projects]: 'Project',
})

export const THREAT_STATUSES = options(Object.values(ThreatStatus))

/** How a threat was found: the threat's `type`. */
export const THREAT_DETECTIONS = [
  { value: 'scan', label: 'URL scan' },
  { value: 'analysis', label: 'File analysis' },
  { value: 'hash', label: 'Known file hash' },
  { value: 'manual', label: 'Recorded by staff' },
] as const

export const CREDIT_STATUSES = options(Object.values(CreditStatus))

export const PLAN_EFFECTIVE = options(Object.values(PlanEffective), {
  [PlanEffective.Now]: 'Now',
  [PlanEffective.Nextcycle]: 'Next billing cycle (downgrades only)',
})

export const PLATFORM_RESOURCE_TYPES = options(Object.values(PlatformResourceType))

export const PROJECT_RESOURCE_TYPES = options(Object.values(ProjectResourceType))

/** Plans an operator moves organizations to. A new plan shows once it is added here. */
export const KNOWN_PLANS = [
  { value: 'tier-0', label: 'Free' },
  { value: 'tier-1-1', label: 'Start' },
  { value: 'tier-1-1-annual', label: 'Start (annual)' },
  { value: 'tier-1', label: 'Pro' },
  { value: 'tier-1-annual', label: 'Pro (annual)' },
  { value: 'tier-2', label: 'Scale' },
  { value: 'auto-1', label: 'Education' },
] as const

/** Roles of an organization's member; a member may hold several. */
export const ORGANIZATION_ROLES = [
  { value: 'owner', label: 'Owner', description: 'Full control, including members and billing.' },
  { value: 'developer', label: 'Developer', description: 'All resources except members and billing writes.' },
  { value: 'editor', label: 'Editor', description: 'Most resources, but not critical backend.' },
  { value: 'analyst', label: 'Analyst', description: 'Read-only access across all resources.' },
  { value: 'billing', label: 'Billing', description: 'Billing and payments only.' },
] as const

export type OrganizationRole = (typeof ORGANIZATION_ROLES)[number]['value']

/** The icon the notification center shows a notification with. */
export const NOTIFICATION_TYPES = [
  { value: 'info', label: 'Info' },
  { value: 'warning', label: 'Warning' },
  { value: 'error', label: 'Error' },
] as const

export function isOneOf<T extends string>(
  value: string | undefined,
  list: readonly { value: T }[],
): value is T {
  return !!value && list.some((item) => item.value === value)
}

/**
 * Statuses of an issued invoice nobody has paid. A `pending` one is the draft
 * of a billing cycle that is still running, which the API refuses to cancel.
 */
export const CANCELLABLE_INVOICE_STATUSES = [
  'due',
  'failed',
  'requires_authentication',
] as const

export function isCancellableInvoice(invoice: { status: string }): boolean {
  return (CANCELLABLE_INVOICE_STATUSES as readonly string[]).includes(
    invoice.status,
  )
}

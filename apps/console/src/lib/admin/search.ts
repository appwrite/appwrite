import { z } from 'zod'
import { stringifySearch } from '@/lib/router-search'

/**
 * Actions an Admin page opens from its URL. A link from another system (a
 * threat report, a support ticket, an alert) can open one prefilled, such as
 * `/admin/projects/<id>?action=block&resourceType=functions&resourceId=<id>`.
 * One link can block organizations, projects and Console accounts together:
 * `/admin/blocks?action=block&organizations=<id>&projects=<id>,<id>&users=<id>`.
 * One link can delete the passwords of several hijacked accounts, which also ends
 * their sessions: `/admin/blocks?action=password&users=<id>,<id>`.
 * `/admin/firewall?action=rule` opens the Console rule form; see
 * `firewall-rule.ts` for what a link can fill in.
 */
export const ADMIN_ACTIONS = [
  'block',
  'unblock',
  'threat',
  'credit',
  'plan',
  'refund',
  'cancel',
  'cache',
  'aggregate',
  'admin',
  'impersonator',
  'staff',
  'member',
  'roles',
  'notification',
  'password',
  'sessions',
  'mfa',
  'verification',
  'rule',
] as const

export type AdminAction = (typeof ADMIN_ACTIONS)[number]

/** Router parses `?amount=5` to a number and `?value=true` to a boolean. */
const text = z.preprocess(
  (value) =>
    value === undefined || value === null || value === ''
      ? undefined
      : String(value),
  z.string().optional(),
)

/**
 * Search params of every Admin page. Lists read the filters, entity pages read
 * `section`, and `action` with the fields after it opens an action prefilled.
 */
export const adminSearchSchema = z.object({
  section: text,
  q: text,
  status: text,
  region: text,
  /** Project page: the organization that owns the project, when known. */
  organizationId: text,
  /** Project resources: the resource kind and its parent (bucket, function). */
  kind: text,
  parentId: text,
  /** Project resources: the member whose access lists them. */
  actor: text,
  /** List filters by exact ID, kept apart from action fields. */
  project: text,
  invoice: text,
  type: text,
  /** Threats page: how the threat was found (scan, analysis, hash, manual). */
  detection: text,
  /** Threats page: the flagged resource, by exact ID. */
  resource: text,
  /** Threats page: the threat shown in the side panel. */
  threatId: text,
  action: z.enum(ADMIN_ACTIONS).optional().catch(undefined),
  /** Staff page: the console user an action is for. */
  userId: text,
  projectId: text,
  resourceType: text,
  resourceId: text,
  mode: text,
  reason: text,
  expiredAt: text,
  description: text,
  amount: text,
  expiration: text,
  billingPlan: text,
  effective: text,
  invoiceId: text,
  /** Update roles: the organization membership to change. */
  membershipId: text,
  /** Send notification: what the user reads. */
  title: text,
  body: text,
  value: text,
  /**
   * Block all: organizations, projects and Console accounts to block together,
   * comma-separated IDs. `users` also lists the accounts of a `password` or
   * `sessions` link.
   */
  organizations: text,
  projects: text,
  users: text,
  /** Create Console rule: its action, name and order. */
  rule: text,
  name: text,
  priority: text,
  /** Create Console rule: conditions as the API takes them, all of which must match. */
  conditions: z.array(z.unknown()).optional().catch(undefined),
  /** Create Console rule: rate limit settings, such as `{"limit":20,"interval":60}`. */
  config: z.record(z.string(), z.unknown()).optional().catch(undefined),
})

export type AdminSearch = z.infer<typeof adminSearchSchema>

/** Fields that belong to an open action; cleared together when it closes. */
export const ADMIN_ACTION_FIELDS = [
  'action',
  'userId',
  'projectId',
  'resourceType',
  'resourceId',
  'mode',
  'reason',
  'expiredAt',
  'description',
  'amount',
  'expiration',
  'billingPlan',
  'effective',
  'invoiceId',
  'membershipId',
  'title',
  'body',
  'value',
  'organizations',
  'projects',
  'users',
  'rule',
  'name',
  'priority',
  'conditions',
  'config',
] as const satisfies readonly (keyof AdminSearch)[]

export type AdminActionSearch = Partial<
  Pick<AdminSearch, (typeof ADMIN_ACTION_FIELDS)[number]>
>

export function withoutAction(search: AdminSearch): AdminSearch {
  const next: AdminSearch = { ...search }
  for (const key of ADMIN_ACTION_FIELDS) delete next[key]
  return next
}

/** Drop empty values so links stay short. */
export function compactSearch<T extends Record<string, unknown>>(search: T): T {
  const next = {} as T
  for (const [key, value] of Object.entries(search)) {
    if (value === undefined || value === null || value === '') continue
    ;(next as Record<string, unknown>)[key] = value
  }
  return next
}

/** Absolute link to the current page with `search`, for sharing an action. */
export function adminShareUrl(pathname: string, search: AdminSearch): string {
  const origin = typeof window === 'undefined' ? '' : window.location.origin
  return `${origin}${pathname}${stringifySearch(compactSearch(search))}`
}

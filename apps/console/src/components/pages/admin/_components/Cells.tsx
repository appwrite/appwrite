import type { ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Badge } from '@/components/ui/badge'
import { adminEntityLink, type AdminEntity } from '@/lib/admin/entities'
import {
  adminOrganizationNamesQueryOptions,
  adminProjectNamesQueryOptions,
  adminUserNamesQueryOptions,
} from '@/lib/react-query/hooks/admin'
import { getPlanBadgeColor, getPlanDisplayName } from '@/lib/utils/plan-badge'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import { cn } from '@/lib/utils'

type BadgeVariant = React.ComponentProps<typeof Badge>['variant']

const STATUS_VARIANTS: Record<string, BadgeVariant> = {
  open: 'error',
  resolved: 'success',
  dismissed: 'inactive',
  active: 'active',
  disabled: 'inactive',
  expired: 'inactive',
  paid: 'success',
  succeeded: 'success',
  success: 'success',
  refunded: 'info',
  partially_refunded: 'info',
  pending: 'pending',
  processing: 'processing',
  failed: 'failed',
  due: 'warning',
  overdue: 'error',
  cancelled: 'inactive',
  blocked: 'error',
  full: 'error',
  readonly: 'warning',
  ready: 'success',
  building: 'processing',
}

export function StatusBadge({ status }: { status: string | undefined | null }) {
  if (!status) return <span className="text-muted-foreground">—</span>
  return (
    <Badge
      variant={STATUS_VARIANTS[status.toLowerCase()] ?? 'outline'}
      className="capitalize"
    >
      {status.split('_').join(' ')}
    </Badge>
  )
}

export function PlanBadge({ plan }: { plan: string | undefined | null }) {
  const canonical = getPlanNameFromTier(plan)
  return (
    <span
      className={cn(
        'inline-flex shrink-0 items-center rounded-md px-1.5 py-0.5 text-[11px] font-medium',
        getPlanBadgeColor(canonical),
      )}
      title={plan ?? undefined}
    >
      {canonical === 'custom' && plan ? plan : getPlanDisplayName(canonical)}
    </span>
  )
}

export function IdCell({ id }: { id: string | undefined | null }) {
  if (!id) return <span className="text-muted-foreground">—</span>
  return <CopyableId id={id} size="sm" />
}

export function When({ date }: { date: string | undefined | null }) {
  if (!date) return <span className="text-muted-foreground">—</span>
  return <DateTooltip date={date} />
}

export function formatAmount(amount: number, currency = 'usd') {
  try {
    return new Intl.NumberFormat(undefined, {
      style: 'currency',
      currency: currency.toUpperCase(),
    }).format(amount)
  } catch {
    return `${amount.toFixed(2)} ${currency.toUpperCase()}`
  }
}

export function Money({
  amount,
  currency,
}: {
  amount: number | undefined | null
  currency?: string
}) {
  if (amount === undefined || amount === null) {
    return <span className="text-muted-foreground">—</span>
  }
  return <span className="tabular-nums">{formatAmount(amount, currency)}</span>
}

/**
 * Names of the organizations, users and projects a page of rows refers to by
 * ID, loaded in one request per kind. Projects need their organization.
 */
export function useAdminNames({
  organizations = [],
  users = [],
  projects = [],
}: {
  organizations?: (string | undefined | null)[]
  users?: (string | undefined | null)[]
  projects?: { organizationId?: string | null; projectId?: string | null }[]
}) {
  const teams = useQuery(adminOrganizationNamesQueryOptions(organizations))
  const people = useQuery(adminUserNamesQueryOptions(users))
  const apps = useQuery(adminProjectNamesQueryOptions(projects))
  return {
    organization: (id: string | undefined | null) =>
      (id && teams.data?.get(id)?.name) || undefined,
    user: (id: string | undefined | null) => {
      const user = id ? people.data?.get(id) : undefined
      return user ? user.name || user.email || undefined : undefined
    },
    project: (id: string | undefined | null) =>
      (id && apps.data?.get(id)?.name) || undefined,
  }
}

/**
 * Link to another entity's Admin page: its name over its ID once the name is
 * known, else the ID alone.
 */
export function EntityLink({
  entity,
  className,
}: {
  entity: AdminEntity
  className?: string
}) {
  if (!entity.id) return <span className="text-muted-foreground">—</span>
  return (
    <Link
      {...adminEntityLink(entity)}
      onClick={(event) => event.stopPropagation()}
      title={entity.name ? `${entity.name} (${entity.id})` : entity.id}
      className={cn('group/link block min-w-0 max-w-[220px]', className)}
    >
      {entity.name ? (
        <>
          <span className="block truncate text-[13px] font-medium text-foreground group-hover/link:underline">
            {entity.name}
          </span>
          <span className="block truncate font-mono text-[11px] text-muted-foreground">
            {entity.id}
          </span>
        </>
      ) : (
        <span className="block truncate font-mono text-[12px] text-foreground/80 group-hover/link:underline">
          {entity.id}
        </span>
      )}
    </Link>
  )
}

/** Two-line cell: a primary value over a muted, monospaced detail. */
export function Stacked({
  primary,
  secondary,
  mono = true,
  className,
}: {
  primary: ReactNode
  secondary?: ReactNode
  mono?: boolean
  className?: string
}) {
  return (
    <div className={cn('min-w-0', className)}>
      <p className="truncate text-[13px] font-medium text-foreground">{primary}</p>
      {secondary ? (
        <p
          className={cn(
            'truncate text-muted-foreground',
            mono ? 'font-mono text-[11px]' : 'text-[12px]',
          )}
        >
          {secondary}
        </p>
      ) : null}
    </div>
  )
}

export type Fact = { label: string; value: ReactNode }

/** Key facts of a record, two columns on wide panes. */
export function Facts({ facts }: { facts: Fact[] }) {
  return (
    <dl className="grid grid-cols-1 gap-x-8 gap-y-3 @md/admin:grid-cols-2">
      {facts.map((fact) => (
        <div
          key={fact.label}
          className="flex min-w-0 items-baseline justify-between gap-4 border-b border-border/60 pb-3"
        >
          <dt className="shrink-0 text-[13px] text-muted-foreground">
            {fact.label}
          </dt>
          <dd className="min-w-0 truncate text-end text-[13px] text-foreground">
            {fact.value ?? <span className="text-muted-foreground">—</span>}
          </dd>
        </div>
      ))}
    </dl>
  )
}

/** Titled block inside a detail pane (settings-card look, no footer). */
export function Panel({
  title,
  description,
  action,
  children,
  className,
}: {
  title: string
  description?: string
  action?: ReactNode
  children: ReactNode
  className?: string
}) {
  return (
    <section
      className={cn(
        'overflow-hidden rounded-xl border border-border bg-card/50',
        className,
      )}
    >
      <div className="flex items-start justify-between gap-3 px-5 py-4">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold text-foreground">{title}</h3>
          {description ? (
            <p className="mt-1 text-[13px] text-muted-foreground">
              {description}
            </p>
          ) : null}
        </div>
        {action}
      </div>
      <div className="border-t border-border" />
      <div className="px-5 py-4">{children}</div>
    </section>
  )
}

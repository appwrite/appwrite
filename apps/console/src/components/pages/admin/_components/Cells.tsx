import type { ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Badge } from '@/components/ui/badge'
import { adminEntityLink, type AdminEntity } from '@/lib/admin/entities'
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
      {status.replace(/_/g, ' ')}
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

/** Link to another entity's Admin page, showing its name or ID. */
export function EntityLink({
  entity,
  children,
  className,
}: {
  entity: AdminEntity
  children?: ReactNode
  className?: string
}) {
  if (!entity.id) return <span className="text-muted-foreground">—</span>
  return (
    <Link
      {...adminEntityLink(entity)}
      onClick={(event) => event.stopPropagation()}
      className={cn(
        'link-neutral min-w-0 truncate font-mono text-[12px] hover:underline',
        entity.name && 'font-sans text-[13px]',
        className,
      )}
    >
      {children ?? entity.name ?? entity.id}
    </Link>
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

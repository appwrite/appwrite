import type { ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import {
  AppWindow,
  Ban,
  Boxes,
  Building2,
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleMinus,
  CircleSlash,
  CircleX,
  Clock,
  Database,
  Eye,
  File,
  Globe,
  HardDrive,
  Hash,
  LoaderCircle,
  Mail,
  MessageSquare,
  Plug,
  Rocket,
  TriangleAlert,
  Undo2,
  UserRound,
  UsersRound,
  Zap,
  type LucideIcon,
} from 'lucide-react'
import { PhotoAvatar } from '@/components/global/shared/Avatar'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Badge } from '@/components/ui/badge'
import {
  ADMIN_ENTITY_LABELS,
  adminEntityLink,
  type AdminEntity,
} from '@/lib/admin/entities'
import {
  BLOCK_LEVEL_LABELS,
  organizationBlockState,
  projectBlockState,
  userBlockState,
  type BlockState,
} from '@/lib/admin/blocks'
import {
  adminOrganizationNamesQueryOptions,
  adminProjectNamesQueryOptions,
  adminUserNamesQueryOptions,
} from '@/lib/react-query/hooks/admin'
import { isAnnualPlanId } from '@/lib/billing/annual-plans'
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

type Icon = LucideIcon

/** An icon beside every status, so it never reads by color alone. */
const STATUS_ICONS: Record<string, Icon> = {
  open: CircleAlert,
  resolved: CircleCheck,
  dismissed: CircleSlash,
  active: CircleCheck,
  disabled: CircleMinus,
  expired: CircleDashed,
  paid: CircleCheck,
  succeeded: CircleCheck,
  success: CircleCheck,
  refunded: Undo2,
  partially_refunded: Undo2,
  pending: Clock,
  processing: LoaderCircle,
  failed: CircleX,
  due: Clock,
  overdue: CircleAlert,
  cancelled: CircleSlash,
  blocked: Ban,
  full: Ban,
  readonly: Eye,
  ready: CircleCheck,
  building: LoaderCircle,
}

/** Icons of the resources threats and blocks name. */
export const RESOURCE_ICONS: Record<string, Icon> = {
  projects: Boxes,
  functions: Zap,
  sites: Globe,
  deployments: Rocket,
  databases: Database,
  buckets: HardDrive,
  files: File,
  users: UserRound,
  mails: Mail,
  platforms: AppWindow,
  providers: Plug,
  topics: Hash,
  subscribers: UsersRound,
  messages: MessageSquare,
}

const ENTITY_TILE_ICONS: Record<AdminEntity['kind'], Icon> = {
  user: UserRound,
  organization: Building2,
  project: Boxes,
}

/** A neutral square holding an icon, the lead of a list cell. */
export function IconTile({ icon: Icon, className }: { icon: Icon; className?: string }) {
  return (
    <span
      className={cn(
        'flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40 text-muted-foreground',
        className,
      )}
      aria-hidden
    >
      <Icon className="h-4 w-4" />
    </span>
  )
}

/** The resource a threat or a block names: its type's icon, type and ID. */
export function ResourceCell({
  type,
  secondary,
  className,
}: {
  type: string
  secondary: ReactNode
  className?: string
}) {
  return (
    <div className={cn('flex min-w-0 items-center gap-3', className)}>
      <IconTile icon={RESOURCE_ICONS[type] ?? Boxes} />
      <Stacked
        primary={<span className="capitalize">{type}</span>}
        secondary={secondary}
        className="min-w-0"
      />
    </div>
  )
}

const SEVERITY_VARIANTS: Record<string, BadgeVariant> = {
  critical: 'error',
  high: 'error',
  medium: 'warning',
  low: 'inactive',
  info: 'inactive',
}

/** A scanner's severity, with a warning sign so it never reads by color alone. */
export function SeverityBadge({ severity }: { severity: string | undefined | null }) {
  if (!severity) return null
  return (
    <Badge
      variant={SEVERITY_VARIANTS[severity.toLowerCase()] ?? 'outline'}
      className="capitalize"
    >
      <TriangleAlert />
      {severity}
    </Badge>
  )
}

const WEEK = 7 * 24 * 60 * 60 * 1000

/**
 * When something lifts or runs out: "Never" when it does not, a clock for
 * within a week, muted once it has passed.
 */
export function ExpiryCell({ date }: { date: string | undefined | null }) {
  if (!date) return <span className="text-muted-foreground">Never</span>
  const left = new Date(date).getTime() - Date.now()
  if (left <= 0) {
    return (
      <span className="inline-flex items-center gap-1.5 text-muted-foreground">
        <CircleDashed className="h-3.5 w-3.5 shrink-0" />
        <DateTooltip date={date} />
      </span>
    )
  }
  if (left <= WEEK) {
    return (
      <span className="inline-flex items-center gap-1.5 text-amber-600 dark:text-amber-400">
        <Clock className="h-3.5 w-3.5 shrink-0" />
        <DateTooltip date={date} />
      </span>
    )
  }
  return <DateTooltip date={date} />
}

/** What is left of a grant: the balance over a thin bar of how much remains. */
export function BalanceCell({
  balance,
  total,
  currency,
}: {
  balance: number
  total: number
  currency?: string
}) {
  const share = total > 0 ? Math.min(1, Math.max(0, balance / total)) : 0
  return (
    <div className="w-32 space-y-1.5" title={`${formatAmount(balance, currency)} of ${formatAmount(total, currency)} left`}>
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-[13px] font-medium tabular-nums text-foreground">
          {formatAmount(balance, currency)}
        </span>
        <span className="text-[11px] tabular-nums text-muted-foreground">
          of {formatAmount(total, currency)}
        </span>
      </div>
      <div className="h-1 overflow-hidden rounded-full bg-muted">
        <div
          className="h-full rounded-full bg-foreground/50"
          style={{ width: `${share * 100}%` }}
        />
      </div>
    </div>
  )
}

function StatusIcon(status: string) {
  const Icon = STATUS_ICONS[status.toLowerCase()]
  return Icon ? <Icon /> : null
}

export function StatusBadge({ status }: { status: string | undefined | null }) {
  if (!status) return <span className="text-muted-foreground">—</span>
  return (
    <Badge
      variant={STATUS_VARIANTS[status.toLowerCase()] ?? 'outline'}
      className="capitalize"
    >
      {StatusIcon(status)}
      {status.split('_').join(' ')}
    </Badge>
  )
}

/**
 * The one mark of a block, wherever Admin shows a user, organization, project
 * or resource: red when everything is refused, amber when some of it is.
 * `compact` keeps the icon alone, for narrow rows.
 */
export function BlockedBadge({
  state,
  label: text,
  compact,
  className,
}: {
  state: BlockState | undefined
  /** In place of the level's own label, for blocks on related entities. */
  label?: string
  compact?: boolean
  className?: string
}) {
  if (!state) return null
  const label = text ?? BLOCK_LEVEL_LABELS[state.level]
  return (
    <Badge
      variant={state.level === 'full' ? 'error' : 'warning'}
      title={`${label}. ${state.detail}`}
      aria-label={compact ? label : undefined}
      className={cn(compact && 'px-1', className)}
    >
      {/* Its own size and colour, so lists that restyle icons leave it. */}
      <Ban className="size-3 text-current" />
      {compact ? null : label}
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
      {isAnnualPlanId(plan) ? ' (annual)' : null}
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
    /** Block state from the same records, so no list pays a call for it. */
    blocked: {
      user: (id: string | undefined | null) => userBlockState(id ? people.data?.get(id) : undefined),
      organization: (id: string | undefined | null) =>
        organizationBlockState(id ? teams.data?.get(id) : undefined),
      project: (id: string | undefined | null) =>
        projectBlockState(id ? apps.data?.get(id)?.blocks : undefined),
    },
    organization: (id: string | undefined | null) =>
      (id && teams.data?.get(id)?.name) || undefined,
    /** The organization's billing tier, once its record has loaded. */
    organizationPlan: (id: string | undefined | null) =>
      (id && teams.data?.get(id)?.billingPlan) || undefined,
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
  withIcon = false,
}: {
  entity: AdminEntity
  className?: string
  /** Lead with the person's avatar, or the kind's icon: for list rows. */
  withIcon?: boolean
}) {
  if (!entity.id) return <span className="text-muted-foreground">—</span>
  const link = (
    <Link
      {...adminEntityLink(entity)}
      onClick={(event) => event.stopPropagation()}
      title={entity.name ? `${entity.name} (${entity.id})` : entity.id}
      className={cn('group/link block min-w-0 max-w-[220px]', !withIcon && className)}
    >
      {/* Always two lines: a name that loads after the row takes the
          kind's place instead of making the row taller. */}
      <span className="flex min-w-0 items-center gap-1.5">
        {entity.name ? (
          <span className="truncate text-[13px] font-medium text-foreground group-hover/link:underline">
            {entity.name}
          </span>
        ) : (
          <span className="truncate text-[13px] text-muted-foreground group-hover/link:underline">
            {ADMIN_ENTITY_LABELS[entity.kind]}
          </span>
        )}
        <BlockedBadge state={entity.blocked} compact />
      </span>
      <span className="block truncate font-mono text-[11px] text-muted-foreground">
        {entity.id}
      </span>
    </Link>
  )
  if (!withIcon) return link
  return (
    <div className={cn('flex min-w-0 items-center gap-3', className)}>
      {entity.kind === 'user' ? (
        <PhotoAvatar userId={entity.id} name={entity.name || entity.id} size="md" />
      ) : (
        <IconTile icon={ENTITY_TILE_ICONS[entity.kind]} />
      )}
      {link}
    </div>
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

/**
 * Content that arrives after the page paints fades in where its space was
 * kept, rather than replacing a pulsing placeholder.
 */
export const REVEAL_CLASSNAME = 'animate-in fade-in-0 duration-200 motion-reduce:animate-none'

/**
 * `loading` keeps a two-line space (an entity link's height) empty while the
 * value is fetched, so the rows below do not move when it arrives.
 */
export type Fact = { label: string; value: ReactNode; loading?: boolean }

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
          <dd
            className={cn(
              'min-w-0 truncate text-end text-[13px] text-foreground',
              // A fact that was loading fades in once it arrives.
              fact.loading === false && REVEAL_CLASSNAME,
            )}
          >
            {fact.loading ? (
              <span className="block h-9" aria-hidden />
            ) : (
              fact.value ?? <span className="text-muted-foreground">—</span>
            )}
          </dd>
        </div>
      ))}
    </dl>
  )
}

/**
 * Titled block inside a detail pane (settings-card look, no footer). `flush`
 * drops the body's padding, for a table that runs to the edges.
 */
export function Panel({
  title,
  description,
  action,
  children,
  className,
  flush = false,
}: {
  title: string
  description?: string
  action?: ReactNode
  children: ReactNode
  className?: string
  flush?: boolean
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
      {flush ? children : <div className="px-5 py-4">{children}</div>}
    </section>
  )
}

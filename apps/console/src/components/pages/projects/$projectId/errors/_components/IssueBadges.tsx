import type { VariantProps } from 'class-variance-authority'
import { Badge, badgeVariants } from '@/components/ui/badge'
import { useT } from '@/lib/i18n/translate'

type Variant = NonNullable<VariantProps<typeof badgeVariants>['variant']>

const STATUSES: Record<string, { label: string; variant: Variant }> = {
  unresolved: { label: 'Unresolved', variant: 'error' },
  resolved: { label: 'Resolved', variant: 'success' },
  ignored: { label: 'Ignored', variant: 'inactive' },
  muted: { label: 'Muted', variant: 'info' },
}

const SUBSTATUSES: Record<string, { label: string; variant: Variant }> = {
  new: { label: 'New', variant: 'processing' },
  regressed: { label: 'Regressed', variant: 'warning' },
  escalating: { label: 'Escalating', variant: 'warning' },
}

const LEVELS: Record<string, { label: string; variant: Variant }> = {
  fatal: { label: 'Fatal', variant: 'error' },
  error: { label: 'Error', variant: 'error' },
  warning: { label: 'Warning', variant: 'warning' },
  info: { label: 'Info', variant: 'info' },
  debug: { label: 'Debug', variant: 'inactive' },
}

/** The issue's status, with its substatus when it says more than `ongoing`. */
export function IssueStatusBadge({
  status,
  substatus,
}: {
  status: string
  substatus?: string
}) {
  const t = useT()
  const current = STATUSES[status] ?? STATUSES.unresolved
  const sub = status === 'unresolved' && substatus && SUBSTATUSES[substatus]
  return (
    <span className="inline-flex items-center gap-1">
      <Badge variant={current.variant} className="text-[10px] shrink-0">
        {t(current.label)}
      </Badge>
      {sub ? (
        <Badge variant={sub.variant} className="text-[10px] shrink-0">
          {t(sub.label)}
        </Badge>
      ) : null}
    </span>
  )
}

export function LevelBadge({ level }: { level: string }) {
  const t = useT()
  const current = LEVELS[level] ?? LEVELS.error
  return (
    <Badge variant={current.variant} className="text-[10px] shrink-0">
      {t(current.label)}
    </Badge>
  )
}

import { Badge } from '@/components/ui/badge'
import type { MongoCurrentOp } from '@/lib/mongo/commands'
import {
  mongoConnectionState,
  type MongoConnectionState,
} from '@/lib/mongo/metrics'
import { useT } from '@/lib/i18n/translate'

const STATE_BADGES: Record<
  MongoConnectionState,
  { label: string; variant: 'success' | 'info' | 'warning' }
> = {
  active: { label: 'Active', variant: 'success' },
  idle: { label: 'Idle', variant: 'info' },
  waiting: { label: 'Waiting for lock', variant: 'warning' },
}

export function MongoConnectionStateBadge({
  operation,
}: {
  operation: MongoCurrentOp
}) {
  const t = useT()
  const badge = STATE_BADGES[mongoConnectionState(operation)]
  return (
    <Badge variant={badge.variant} className="shrink-0 text-[10px]">
      {t(badge.label)}
    </Badge>
  )
}

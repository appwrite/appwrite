import { AlertTriangle } from 'lucide-react'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  DEDICATED_DB_SAFEGUARD_DESCRIPTIONS,
  type DedicatedDatabaseSafeguard,
} from '@/lib/databases/dedicated-database-safeguards'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/**
 * Marks a nav item whose page turns on a protection the database is missing,
 * so the "not fully protected" banner points somewhere. Renders nothing when
 * `gaps` is empty.
 */
export function DedicatedDatabaseSafeguardWarningIcon({
  gaps,
  className,
}: {
  gaps: readonly DedicatedDatabaseSafeguard[]
  className?: string
}) {
  const t = useT()
  if (gaps.length === 0) return null

  const message = gaps
    .map((gap) => t(DEDICATED_DB_SAFEGUARD_DESCRIPTIONS[gap]))
    .join(' ')

  return (
    <TooltipProvider delayDuration={0}>
      <Tooltip>
        <TooltipTrigger asChild>
          <span
            className={cn('inline-flex shrink-0', className)}
            data-testid="database-safeguard-warning"
          >
            <AlertTriangle
              className="h-3.5 w-3.5 text-amber-500 dark:text-amber-400"
              aria-label={message}
            />
          </span>
        </TooltipTrigger>
        <TooltipContent side="top" className="max-w-xs">
          <p className="text-[13px]">{message}</p>
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}

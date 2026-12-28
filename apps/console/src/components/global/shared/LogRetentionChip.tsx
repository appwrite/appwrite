import type { ReactNode } from 'react'
import { Clock } from 'lucide-react'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type LogRetentionChipProps = {
  /**
   * How long the plan keeps the logs, in English: `7 days`, `1 hour` or
   * `Unlimited`. Translated at render.
   */
  label: string
  tooltipTitle: string
  tooltipDescription: ReactNode
}

/**
 * How long the plan keeps the logs of a list, for the toolbar of a
 * `ServiceHeader` (`beforeRefreshButtons`). The tooltip says what that means
 * for the list.
 */
export function LogRetentionChip({
  label,
  tooltipTitle,
  tooltipDescription,
}: LogRetentionChipProps) {
  const t = useT()
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-label={`${t('Retention')} ${t(label)}`}
          className={cn(
            'inline-flex max-w-[10.5rem] shrink-0 items-center gap-1.5 rounded-md px-1.5 py-1 text-start sm:max-w-[13rem]',
            'border border-transparent text-muted-foreground',
            'hover:border-border hover:bg-muted/50 hover:text-foreground',
            'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
          )}
        >
          <Clock className="h-3.5 w-3.5 shrink-0 text-blue-600 dark:text-blue-400" />
          <span className="min-w-0 truncate text-[11px] leading-tight">
            <span className="hidden text-muted-foreground @[560px]:inline">
              {t('Retention')}{' '}
            </span>
            <span className="font-medium text-foreground">{t(label)}</span>
          </span>
        </button>
      </TooltipTrigger>
      <TooltipContent
        side="bottom"
        align="end"
        className="max-w-sm text-[12px] leading-snug text-balance"
      >
        <p className="font-medium text-background">{tooltipTitle}</p>
        <p className="mt-1.5 text-background/85">{tooltipDescription}</p>
      </TooltipContent>
    </Tooltip>
  )
}

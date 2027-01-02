import { getIntlLocale } from '@/lib/i18n/date-format'
import { useOrganizationPlan, usePostgresDatabaseExtensions } from '@/lib/react-query/hooks'
import { useProject } from '@/lib/react-query/hooks/projects'
import { cn } from '@/lib/utils'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useT } from '@/lib/i18n/translate'

type PostgresExtensionsHeaderLimitProps = {
  projectId: string
  databaseId: string
}

export function PostgresExtensionsHeaderLimit({
  projectId,
  databaseId,
}: PostgresExtensionsHeaderLimitProps) {
  const t = useT()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)
  const { installed, isLoading } = usePostgresDatabaseExtensions(
    projectId,
    databaseId,
  )

  const maxExtensions = plan?.dedicatedDatabases?.maxExtensions
  if (maxExtensions == null || maxExtensions <= 0) return null

  const installedCount = installed.length
  const usagePercent = (installedCount / maxExtensions) * 100

  const usageTone =
    usagePercent >= 90 ? 'critical' : usagePercent >= 75 ? 'warning' : 'normal'

  const tooltipText = isLoading
    ? t('This plan allows up to {count} database extensions.').replace('{count}', String(maxExtensions))
    : t('{used} of {limit} extensions are installed on this database.').replace('{used}', String(installedCount)).replace('{limit}', String(maxExtensions))

  const inlineLabel = `${installedCount.toLocaleString(getIntlLocale())} / ${maxExtensions.toLocaleString(getIntlLocale())}`

  return (
    <TooltipProvider delayDuration={200}>
      <Tooltip>
        <TooltipTrigger asChild>
          <span
            className={cn(
              'shrink-0 text-[12px] font-normal tabular-nums',
              usageTone === 'critical' && 'text-destructive',
              usageTone === 'warning' && 'text-amber-600 dark:text-amber-500',
              usageTone === 'normal' && 'text-muted-foreground',
            )}
          >
            {inlineLabel}
          </span>
        </TooltipTrigger>
        <TooltipContent side="bottom" className="max-w-xs text-[12px]">
          {tooltipText}
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}

import { Badge } from '@/components/ui/badge'
import { getAIRegionLabel, type AIDataTerms } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

interface DataTermsBadgesProps {
  /** What a provider or a model declares about the data it is sent. */
  terms: AIDataTerms
  className?: string
}

/**
 * The data terms of a provider or a model, as the AI data policy reads them:
 * whether it may keep the data, whether it may train on it, and where it runs.
 */
export function DataTermsBadges({ terms, className }: DataTermsBadgesProps) {
  const t = useT()

  return (
    <div className={cn('flex flex-wrap items-center gap-1', className)}>
      <Badge
        variant={terms.retention ? 'warning' : 'success'}
        className="text-[10px] shrink-0"
      >
        {terms.retention ? t('Keeps data') : t('No retention')}
      </Badge>
      <Badge
        variant={terms.training ? 'warning' : 'success'}
        className="text-[10px] shrink-0"
      >
        {terms.training ? t('May train on data') : t('No training')}
      </Badge>
      <Badge
        variant="info"
        className="text-[10px] shrink-0"
        title={terms.region ? t(getAIRegionLabel(terms.region)) : undefined}
      >
        {terms.region ? terms.region.toUpperCase() : t('Region not declared')}
      </Badge>
    </div>
  )
}

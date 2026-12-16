import { Badge } from '@/components/ui/badge'
import type { AIGeneration } from '@/lib/appwrite/ai'
import {
  AI_GENERATION_MODE_LABELS,
  getGenerationMode,
} from '@/lib/ai/generation-display'
import {
  AI_GENERATION_TYPE_ICONS,
  AI_GENERATION_TYPE_LABELS,
  formatGenerationCount,
  getGenerationStatusBadge,
  getGenerationUsage,
} from '@/lib/ai/generations'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** What a generation made, as its icon and name. */
export function GenerationType({
  type,
  className,
}: {
  type: AIGeneration['type']
  className?: string
}) {
  const t = useT()
  // A type the Console doesn't know yet still gets a row.
  const Icon = AI_GENERATION_TYPE_ICONS[type] ?? AI_PRODUCT_ICON
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1.5 text-[13px] text-foreground',
        className,
      )}
    >
      <Icon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
      {t(AI_GENERATION_TYPE_LABELS[type] ?? type)}
    </span>
  )
}

export function GenerationStatusBadge({ status }: { status: string }) {
  const t = useT()
  const badge = getGenerationStatusBadge(status)
  return <Badge variant={badge.variant}>{t(badge.label)}</Badge>
}

/** How the generation ran: `Async`, `Streamed` or `Sync`. */
export function GenerationMode({ generation }: { generation: AIGeneration }) {
  const t = useT()
  return <>{t(AI_GENERATION_MODE_LABELS[getGenerationMode(generation)])}</>
}

/**
 * What the generation used, by what its model bills: `1.2K → 340 tokens`,
 * `420 characters` or `8s video`. A hyphen while there is nothing to show.
 */
export function GenerationUsage({ generation }: { generation: AIGeneration }) {
  const t = useT()
  const usage = getGenerationUsage(generation)
  if (!usage) return <>-</>
  if (usage.kind === 'seconds') {
    return (
      <>{t('{seconds}s video').replace('{seconds}', String(usage.seconds))}</>
    )
  }
  if (usage.kind === 'characters') {
    return (
      <>
        {t('{count} characters').replace(
          '{count}',
          formatGenerationCount(usage.characters),
        )}
      </>
    )
  }
  // Input, then output: the pair reads left to right in every language, so
  // only the words around it follow the direction of the page.
  const [before, after = ''] = t('{usage} tokens').split('{usage}')
  return (
    <>
      {before}
      <span dir="ltr">
        {formatGenerationCount(usage.input)} →{' '}
        {formatGenerationCount(usage.output)}
      </span>
      {after}
    </>
  )
}

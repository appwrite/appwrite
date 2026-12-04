import type { Models } from '@appwrite.io/console'
import { Badge } from '@/components/ui/badge'
import { useT } from '@/lib/i18n/translate'
import {
  getMessagePreview,
  getPushDataSummary,
  isDataOnlyPush,
} from '@/lib/messaging/message-preview'

/**
 * The line a message is known by in lists. A data-only push has no title, so
 * it shows its custom data instead of reading as empty.
 */
export function MessagePreview({ message }: { message: Models.Message }) {
  const t = useT()
  if (isDataOnlyPush(message)) {
    return (
      <span className="flex min-w-0 max-w-[420px] items-center gap-2">
        <Badge variant="info" className="shrink-0 text-[10px]">
          {t('Data only')}
        </Badge>
        <span className="truncate font-mono text-[12px] font-normal text-muted-foreground">
          {getPushDataSummary(message)}
        </span>
      </span>
    )
  }
  return <>{getMessagePreview(message) ?? t('No content')}</>
}

import type { Models } from '@appwrite.io/console'
import { Badge } from '@/components/ui/badge'
import { useT } from '@/lib/i18n/translate'
import {
  getMessagePreview,
  getPushDataContent,
  getPushDataKeys,
  isDataOnlyPush,
} from '@/lib/messaging/message-preview'

const SHOWN_KEYS = 3

/**
 * The line a message is known by in lists. A data-only push has no title of
 * its own, so it reads as its data: the title the app will show from it if it
 * carries one, otherwise its keys.
 */
export function MessagePreview({ message }: { message: Models.Message }) {
  const t = useT()
  if (!isDataOnlyPush(message)) {
    return <>{getMessagePreview(message) ?? t('No content')}</>
  }
  const { title } = getPushDataContent(message)
  const keys = getPushDataKeys(message)
  const hidden = keys.length - SHOWN_KEYS
  return (
    <span className="flex min-w-0 max-w-[420px] items-center gap-2">
      {title ? (
        <span className="truncate font-normal text-muted-foreground">
          {title}
        </span>
      ) : (
        <span className="truncate font-mono text-[12px] font-normal text-muted-foreground">
          {keys.slice(0, SHOWN_KEYS).join(', ')}
          {hidden > 0 && `, +${hidden}`}
        </span>
      )}
      <Badge variant="info" className="shrink-0 text-[10px]">
        {t('Data only')}
      </Badge>
    </span>
  )
}

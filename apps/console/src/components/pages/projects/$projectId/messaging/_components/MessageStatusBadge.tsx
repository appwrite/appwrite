import { Loader2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { useT } from '@/lib/i18n/translate'
import { localizeResourceStatusLabel } from '@/lib/i18n/resource-status-labels'

/** A message's delivery status, in the style every messaging list uses. */
export function MessageStatusBadge({ status }: { status: string }) {
  const t = useT()

  if (status === 'sent') {
    return (
      <Badge variant="success" className="text-[10px] shrink-0">
        {t('Sent')}
      </Badge>
    )
  }
  if (status === 'processing') {
    return (
      <div className="flex items-center gap-2">
        <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />
        <Badge variant="processing" className="text-[10px] shrink-0">
          {t('Processing')}
        </Badge>
      </div>
    )
  }
  if (status === 'failed') {
    return (
      <Badge variant="error" className="text-[10px] shrink-0">
        {t('Failed')}
      </Badge>
    )
  }
  if (status === 'draft') {
    return (
      <Badge variant="info" className="text-[10px] shrink-0">
        {t('Draft')}
      </Badge>
    )
  }
  if (status === 'scheduled') {
    return (
      <Badge variant="warning" className="text-[10px] shrink-0">
        {t('Scheduled')}
      </Badge>
    )
  }
  return (
    <Badge variant="info" className="text-[10px] shrink-0 capitalize">
      {localizeResourceStatusLabel(status, t)}
    </Badge>
  )
}

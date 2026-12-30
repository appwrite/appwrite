import type { Models } from '@appwrite.io/console'
import { useQuery } from '@tanstack/react-query'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Skeleton } from '@/components/ui/skeleton'
import { issueEventQueryOptions } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { EventDetails } from './EventDetails'

/** One event of an issue; the listed copy shows until its full document arrives. */
export function EventDrawer({
  projectId,
  issueId,
  event,
  onOpenChange,
}: {
  projectId: string
  issueId: string
  event: Models.ErrorEvent | null
  onOpenChange: (open: boolean) => void
}) {
  const t = useT()
  const { data } = useQuery(
    issueEventQueryOptions(projectId, issueId, event?.$id),
  )
  const shown = data ?? event

  return (
    <BaseDrawer
      open={!!event}
      onOpenChange={onOpenChange}
      title={shown?.type || t('Event')}
      description={shown?.message}
      maxWidth="sm:max-w-2xl"
    >
      <div className="border-b border-border flex-shrink-0" />
      <ScrollArea className="flex-1 min-h-0">
        <div className="px-6 py-6">
          {shown ? (
            <EventDetails event={shown} />
          ) : (
            <Skeleton className="h-40 w-full" />
          )}
        </div>
      </ScrollArea>
    </BaseDrawer>
  )
}

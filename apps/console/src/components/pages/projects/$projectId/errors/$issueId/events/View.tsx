import { useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { useQuery } from '@tanstack/react-query'
import { List } from 'lucide-react'
import { issueEventsQueryOptions } from '@/lib/react-query/hooks'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useT } from '@/lib/i18n/translate'
import { LevelBadge } from '../../_components/IssueBadges'
import { EventDrawer } from '../../_components/EventDrawer'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

/** Every event of the issue, newest first. */
export function View({
  projectId,
  issueId,
  page,
  limit,
  onPageChange,
  onPageSizeChange,
}: {
  projectId: string
  issueId: string
  /** 1-indexed, as the link names it. */
  page: number
  limit: number
  onPageChange: (page: number) => void
  onPageSizeChange: (limit: number) => void
}) {
  const t = useT()
  // Keeps the current page on screen until the next one arrives.
  const { data, isLoading } = useQuery(
    issueEventsQueryOptions(projectId, issueId, page - 1, limit),
  )
  const [selected, setSelected] = useState<Models.ErrorEvent | null>(null)
  const events = data?.events ?? []

  if (isLoading && events.length === 0) return null

  return (
    <div className="flex flex-col gap-4">
      {events.length > 0 ? (
        <>
          <div className="rounded-lg border border-border bg-card overflow-hidden">
            <Table>
              <TableHeader>
                <TableRow className="hover:bg-transparent border-b border-border">
                  <TableHead className={HEAD_CLASS}>{t('Time')}</TableHead>
                  <TableHead className={HEAD_CLASS}>{t('Level')}</TableHead>
                  <TableHead className={HEAD_CLASS}>{t('Message')}</TableHead>
                  <TableHead className={HEAD_CLASS}>
                    {t('Environment')}
                  </TableHead>
                  <TableHead className={HEAD_CLASS}>{t('Release')}</TableHead>
                  <TableHead className={HEAD_CLASS}>{t('User')}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {events.map((event) => (
                  <TableRow
                    key={event.$id}
                    className="cursor-pointer"
                    onClick={() => setSelected(event)}
                  >
                    <TableCell className="px-4 py-3">
                      <DateTooltip
                        date={event.time}
                        className="text-[13px] text-muted-foreground"
                      />
                    </TableCell>
                    <TableCell className="px-4 py-3">
                      <LevelBadge level={event.level} />
                    </TableCell>
                    <TableCell className="max-w-[320px] px-4 py-3">
                      <p className="truncate font-mono text-[12px] text-foreground">
                        {event.message || event.type || '-'}
                      </p>
                    </TableCell>
                    <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                      {event.environment || '-'}
                    </TableCell>
                    <TableCell className="px-4 py-3 font-mono text-[12px] text-muted-foreground">
                      {event.release || '-'}
                    </TableCell>
                    <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                      {event.userEmail || event.userId || '-'}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
          <Pagination
            currentPage={page}
            totalItems={data?.total ?? 0}
            pageSize={limit}
            onPageChange={onPageChange}
            onPageSizeChange={onPageSizeChange}
            itemLabel={t('events')}
          />
        </>
      ) : (
        <EmptyState
          icon={List}
          title={t('No events yet')}
          description={t('Events of this issue will appear here.')}
          variant="card"
        />
      )}

      <EventDrawer
        projectId={projectId}
        issueId={issueId}
        event={selected}
        onOpenChange={(open) => {
          if (!open) setSelected(null)
        }}
      />
    </div>
  )
}

import type { ReactNode } from 'react'
import { Clock } from 'lucide-react'
import { Pagination } from '@/components/global/shared/Pagination'
import { Skeleton } from '@/components/ui/skeleton'
import { cn } from '@/lib/utils'

/**
 * The parts of the full-width logs table (function executions, site logs),
 * for other lists that look the same, such as AI generations.
 */

/** A header cell that sticks to the top of the scrolling list. */
export const LOGS_TABLE_HEAD_CLASS =
  'sticky top-0 z-10 bg-background px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground shadow-[inset_0_-1px_0_var(--border)]'

/** The first and last cells of a row line up with the page header. */
export const LOGS_TABLE_START_CELL_CLASS = 'ps-6 sm:ps-8'
export const LOGS_TABLE_END_CELL_CLASS = 'pe-6 sm:pe-8'

export const LOGS_TABLE_PAGE_SIZE_OPTIONS = [10, 25, 50, 100]

/** A short value, such as a trigger or a request method. */
export function LogsChip({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return (
    <code
      className={cn(
        'rounded bg-muted/50 px-1.5 py-0.5 text-[12px] font-mono text-foreground',
        className,
      )}
    >
      {children}
    </code>
  )
}

/** A formatted duration, `-` when there is none. */
export function LogsDuration({ children }: { children: ReactNode }) {
  return (
    <div className="flex items-center gap-2">
      <Clock className="h-4 w-4 shrink-0 text-muted-foreground" />
      <code className="text-[12px] font-mono text-muted-foreground">
        {children}
      </code>
    </div>
  )
}

export function LogsPaginationSkeleton() {
  return (
    <div className="h-[54px] shrink-0 border-t border-border bg-background px-4 sm:px-6">
      <div className="@container flex h-full min-h-8 w-full items-center justify-between gap-2 py-3">
        <div className="flex min-w-0 items-center gap-3">
          <Skeleton className="hidden h-4 w-36 @[600px]:block" />
          <div className="hidden items-center gap-2 @[800px]:flex">
            <Skeleton className="h-4 w-8" />
            <Skeleton className="h-8 w-[72px] rounded-md" />
            <Skeleton className="h-4 w-14" />
          </div>
        </div>
        <Skeleton className="h-8 w-[200px] max-w-[45%] shrink-0 rounded-md" />
      </div>
    </div>
  )
}

export function LogsPaginationFooter({
  currentPage,
  total,
  pageSize,
  onPageChange,
  onPageSizeChange,
  itemLabel,
}: {
  currentPage: number
  total: number
  pageSize: number
  onPageChange: (page: number) => void
  onPageSizeChange: (size: number) => void
  itemLabel: string
}) {
  return (
    <div className="h-[54px] shrink-0 border-t border-border bg-background px-4 sm:px-6">
      <Pagination
        currentPage={currentPage}
        totalItems={total}
        pageSize={pageSize}
        pageSizeOptions={LOGS_TABLE_PAGE_SIZE_OPTIONS}
        onPageChange={onPageChange}
        onPageSizeChange={onPageSizeChange}
        itemLabel={itemLabel}
        className="mt-0 h-full min-h-0 border-0 py-0"
      />
    </div>
  )
}

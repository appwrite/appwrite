import type { ReactNode } from 'react'
import type { InfiniteData, UseInfiniteQueryResult } from '@tanstack/react-query'
import { AppwriteException } from '@appwrite.io/console'
import { Loader2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { AdminPage } from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'

export type AdminColumn<T> = {
  key: string
  header: string
  cell: (row: T) => ReactNode
  className?: string
}

/**
 * Why the Admin API refused, in words an operator can act on. The API answers
 * only in the manager region and only to accounts with the `admin` flag.
 */
export function adminErrorMessage(error: unknown): string {
  if (error instanceof AppwriteException) {
    if (error.type === 'general_access_forbidden') {
      return 'The Admin API refused this account. It needs the admin flag (task-update-user-admin).'
    }
    if (error.type === 'admin_region_unsupported') {
      return 'This endpoint does not serve the Admin API. It answers only in the manager region (fra).'
    }
    if (error.type === 'user_unauthorized') {
      return 'The Admin API needs a Console session. Sign in again.'
    }
    return error.message
  }
  return error instanceof Error ? error.message : 'Something went wrong.'
}

export function AdminTable<T extends { $id: string }>({
  query,
  columns,
  onRowClick,
  rowActions,
  emptyTitle,
  emptyDescription,
  selectedId,
}: {
  query: UseInfiniteQueryResult<InfiniteData<AdminPage<T>, unknown>>
  columns: AdminColumn<T>[]
  onRowClick?: (row: T) => void
  rowActions?: (row: T) => ReactNode
  emptyTitle: string
  emptyDescription?: string
  selectedId?: string
}) {
  const rows = query.data?.pages.flatMap((page) => page.items) ?? []
  const total = query.data?.pages[0]?.total ?? 0

  if (query.isError) {
    return (
      <div className="m-4 rounded-lg border border-red-500/30 bg-red-500/5 px-4 py-3 text-[13px] text-red-600 dark:text-red-400">
        {adminErrorMessage(query.error)}
      </div>
    )
  }

  if (query.isPending) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-[13px] text-muted-foreground">
        <Loader2 className="h-4 w-4 animate-spin" />
        Loading
      </div>
    )
  }

  if (rows.length === 0) {
    return (
      <div className="px-6 py-16 text-center">
        <p className="text-[14px] font-medium text-foreground">{emptyTitle}</p>
        {emptyDescription ? (
          <p className="mt-1 text-[13px] text-muted-foreground">
            {emptyDescription}
          </p>
        ) : null}
      </div>
    )
  }

  return (
    <div className="min-w-0">
      <Table>
        <TableHeader>
          <TableRow className="hover:bg-transparent border-b border-border">
            {columns.map((column) => (
              <TableHead
                key={column.key}
                className={cn(
                  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider',
                  column.className,
                )}
              >
                {column.header}
              </TableHead>
            ))}
            {rowActions ? (
              <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-right w-[56px]" />
            ) : null}
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((row) => (
            <TableRow
              key={row.$id}
              data-state={row.$id === selectedId ? 'selected' : undefined}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
              className={cn(onRowClick && 'cursor-pointer')}
            >
              {columns.map((column) => (
                <TableCell
                  key={column.key}
                  className={cn('px-4 py-3 text-[13px]', column.className)}
                >
                  {column.cell(row)}
                </TableCell>
              ))}
              {rowActions ? (
                <TableCell
                  className="px-4 py-3 text-right"
                  onClick={(event) => event.stopPropagation()}
                >
                  {rowActions(row)}
                </TableCell>
              ) : null}
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <div className="flex items-center justify-between gap-3 border-t border-border px-4 py-3 text-[12px] text-muted-foreground">
        <span className="tabular-nums">
          {rows.length} of {total >= 5000 ? '5000+' : total}
        </span>
        {query.hasNextPage ? (
          <Button
            size="sm"
            variant="outline"
            className="h-8 text-[13px]"
            disabled={query.isFetchingNextPage}
            onClick={() => void query.fetchNextPage()}
          >
            {query.isFetchingNextPage ? 'Loading' : 'Load more'}
          </Button>
        ) : null}
      </div>
    </div>
  )
}

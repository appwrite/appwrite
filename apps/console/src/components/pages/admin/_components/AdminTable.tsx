import { useState, type ComponentType, type ReactNode } from 'react'
import type { UseQueryResult } from '@tanstack/react-query'
import { AppwriteException } from '@appwrite.io/console'
import { CircleAlert, Inbox } from 'lucide-react'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  FIRST_PAGE,
  type AdminPage,
  type AdminPaging,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'

export type AdminColumn<T> = {
  key: string
  header: string
  cell: (row: T) => ReactNode
  className?: string
}

const PAGE_SIZE_OPTIONS = [25, 50, 100]
const SKELETON_ROWS = 8

export const HEAD_CLASSNAME =
  'sticky top-0 z-10 bg-background px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground shadow-[inset_0_-1px_0_var(--border)]'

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

/**
 * The page a list shows. It goes back to the first page when `resetKey`
 * (the list's filters and search) changes.
 */
export function useAdminPaging(resetKey: unknown) {
  const key = JSON.stringify(resetKey ?? null)
  const [state, setState] = useState({ key, paging: FIRST_PAGE })
  if (state.key !== key) {
    setState({ key, paging: { ...state.paging, page: 1 } })
  }
  const paging = state.key === key ? state.paging : { ...state.paging, page: 1 }
  const setPaging = (next: AdminPaging) => setState({ key, paging: next })
  return [paging, setPaging] as const
}

/** Placeholder rows while a list loads. */
export function SkeletonRows({ columns, rows = SKELETON_ROWS }: { columns: number; rows?: number }) {
  return (
    <>
      {Array.from({ length: rows }, (_, index) => (
        <TableRow key={index} className="hover:bg-transparent">
          {Array.from({ length: columns }, (_, column) => (
            <TableCell key={column} className="px-4 py-3.5">
              <Skeleton className="h-4 w-[70%] max-w-[160px]" />
            </TableCell>
          ))}
        </TableRow>
      ))}
    </>
  )
}

/** The pane's message when a list has nothing to show. */
export function AdminEmpty({
  icon = Inbox,
  title,
  description,
}: {
  icon?: ComponentType<{ className?: string }>
  title: string
  description?: string
}) {
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center px-6 py-16">
      <EmptyState icon={icon} title={title} description={description} isEmpty />
    </div>
  )
}

/** The pane's message when a list cannot load. */
export function AdminError({ error }: { error: unknown }) {
  return (
    <div className="m-4 flex items-start gap-2.5 rounded-lg border border-red-500/30 bg-red-500/5 px-4 py-3 text-[13px] text-red-600 dark:text-red-400">
      <CircleAlert className="mt-0.5 h-4 w-4 shrink-0" />
      <p className="min-w-0">{adminErrorMessage(error)}</p>
    </div>
  )
}

/**
 * One page of an Admin list: a sticky header, rows, and the Console's
 * pagination pinned under them.
 */
export function AdminTable<T extends { $id: string }>({
  query,
  paging,
  onPagingChange,
  columns,
  onRowClick,
  rowActions,
  emptyTitle,
  emptyDescription,
  emptyIcon = Inbox,
  itemLabel = 'rows',
  selectedId,
}: {
  query: UseQueryResult<AdminPage<T>>
  paging: AdminPaging
  onPagingChange: (paging: AdminPaging) => void
  columns: AdminColumn<T>[]
  onRowClick?: (row: T) => void
  rowActions?: (row: T) => ReactNode
  emptyTitle: string
  emptyDescription?: string
  emptyIcon?: ComponentType<{ className?: string }>
  itemLabel?: string
  selectedId?: string
}) {
  const rows = query.data?.items ?? []
  const total = query.data?.total ?? 0

  if (query.isError) return <AdminError error={query.error} />

  if (!query.isPending && rows.length === 0 && paging.page === 1) {
    return <AdminEmpty icon={emptyIcon} title={emptyTitle} description={emptyDescription} />
  }

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div
        className={cn(
          'min-h-0 flex-1 overflow-auto transition-opacity',
          query.isPlaceholderData && 'opacity-60',
        )}
      >
        <Table>
          <TableHeader>
            <TableRow className="border-0 hover:bg-transparent">
              {columns.map((column) => (
                <TableHead
                  key={column.key}
                  className={cn(HEAD_CLASSNAME, column.className)}
                >
                  {column.header}
                </TableHead>
              ))}
              {rowActions ? (
                <TableHead className={cn(HEAD_CLASSNAME, 'w-[56px]')} />
              ) : null}
            </TableRow>
          </TableHeader>
          <TableBody>
            {query.isPending
              ? <SkeletonRows columns={columns.length + (rowActions ? 1 : 0)} />
              : rows.map((row) => (
                  <TableRow
                    key={row.$id}
                    data-state={row.$id === selectedId ? 'selected' : undefined}
                    onClick={onRowClick ? () => onRowClick(row) : undefined}
                    className={cn('group/row', onRowClick && 'cursor-pointer')}
                  >
                    {columns.map((column) => (
                      <TableCell
                        key={column.key}
                        className={cn(
                          'px-4 py-3 align-middle text-[13px]',
                          column.className,
                        )}
                      >
                        {column.cell(row)}
                      </TableCell>
                    ))}
                    {rowActions ? (
                      <TableCell
                        className="px-4 py-3 text-end"
                        onClick={(event) => event.stopPropagation()}
                      >
                        {rowActions(row)}
                      </TableCell>
                    ) : null}
                  </TableRow>
                ))}
          </TableBody>
        </Table>
      </div>
      <div className="h-[54px] shrink-0 border-t border-border bg-background px-4">
        <Pagination
          currentPage={paging.page}
          totalItems={total}
          pageSize={paging.limit}
          pageSizeOptions={PAGE_SIZE_OPTIONS}
          onPageChange={(page) => onPagingChange({ ...paging, page })}
          onPageSizeChange={(limit) => onPagingChange({ page: 1, limit })}
          itemLabel={itemLabel}
          className="mt-0 h-full min-h-0 border-0 py-0"
          scrollToTopOnPageChange={false}
        />
      </div>
    </div>
  )
}

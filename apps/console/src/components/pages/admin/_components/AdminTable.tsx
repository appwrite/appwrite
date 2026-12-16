import { useRef, useState, type ComponentType, type ReactNode } from 'react'
import type { UseQueryResult } from '@tanstack/react-query'
import { AppwriteException } from '@appwrite.io/console'
import { CircleAlert, Inbox } from 'lucide-react'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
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
import { AdminContextMenu, AdminRowMenu, type AdminMenu } from './RowMenu'

export type AdminColumn<T> = {
  key: string
  header: string
  cell: (row: T) => ReactNode
  className?: string
}

/**
 * Rows picked for a bulk action. While any are picked, the Console's bulk
 * bar floats at the bottom of the screen with their count, Cancel and the
 * buttons `bar` returns for them.
 */
export type AdminSelection<T> = {
  ids: string[]
  onChange: (ids: string[]) => void
  bar: (rows: T[]) => ReactNode
}

/**
 * Picked rows of one page: cleared when `resetKey` (filters and page)
 * changes, so a bulk action never reaches rows that are out of sight.
 */
export function useAdminSelection(resetKey: unknown) {
  const key = JSON.stringify(resetKey ?? null)
  const [state, setState] = useState<{ key: string; ids: string[] }>({ key, ids: [] })
  const ids = state.key === key ? state.ids : []
  if (state.key !== key) setState({ key, ids: [] })
  return [ids, (next: string[]) => setState({ key, ids: next })] as const
}

/**
 * The actions column stays at the end of a wide list, so its buttons are in
 * reach without scrolling sideways.
 */
const STICKY_END_CLASSNAME =
  'sticky end-0 bg-background shadow-[inset_1px_0_0_var(--border)]'

const PAGE_SIZE_OPTIONS = [25, 50, 100]
const SKELETON_ROWS = 8

/**
 * The pick column. The base table cells drop their end padding around a
 * checkbox, which shrinks the column to the box itself and lets the next
 * sticky header paint over its edge, shadow and focus ring.
 */
const CHECKBOX_CELL_CLASSNAME = 'w-[44px] [&:has([role=checkbox])]:pe-1'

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
            <TableCell key={column} className="px-4 py-3">
              {/* Two lines, the height of a name over an ID. */}
              <div className="space-y-1.5 py-0.5">
                <Skeleton className="h-3.5 w-[70%] max-w-[160px]" />
                <Skeleton className="h-3 w-[45%] max-w-[110px]" />
              </div>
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
  rowMenu,
  emptyTitle,
  emptyDescription,
  emptyIcon = Inbox,
  itemLabel = 'rows',
  selectedId,
  selection,
  rowActionsClassName = 'w-[56px]',
}: {
  query: UseQueryResult<AdminPage<T>>
  paging: AdminPaging
  onPagingChange: (paging: AdminPaging) => void
  columns: AdminColumn<T>[]
  onRowClick?: (row: T) => void
  /** Quick buttons before the row's ⋯ menu. */
  rowActions?: (row: T) => ReactNode
  /** The row's menu: the ⋯ button, and a right-click anywhere on the row. */
  rowMenu?: (row: T) => AdminMenu | null
  emptyTitle: string
  emptyDescription?: string
  emptyIcon?: ComponentType<{ className?: string }>
  itemLabel?: string
  selectedId?: string
  selection?: AdminSelection<T>
  /** Width of the actions column, for rows with several buttons. */
  rowActionsClassName?: string
}) {
  const rows = query.data?.items ?? []
  const total = query.data?.total ?? 0
  const picked = new Set(selection?.ids ?? [])
  const pickedRows = rows.filter((row) => picked.has(row.$id))
  const lastPicked = useRef<number | null>(null)

  /** Shift-click picks every row between the last one and this one. */
  const pick = (index: number, range: boolean) => {
    if (!selection) return
    const row = rows[index]
    if (!row) return
    const on = !picked.has(row.$id)
    const from = range && lastPicked.current !== null ? Math.min(lastPicked.current, index) : index
    const to = range && lastPicked.current !== null ? Math.max(lastPicked.current, index) : index
    const next = new Set(picked)
    for (const item of rows.slice(from, to + 1)) {
      if (on) next.add(item.$id)
      else next.delete(item.$id)
    }
    lastPicked.current = index
    selection.onChange(rows.filter((item) => next.has(item.$id)).map((item) => item.$id))
  }
  const allPicked = rows.length > 0 && pickedRows.length === rows.length
  const hasActions = !!rowActions || !!rowMenu

  if (query.isError) return <AdminError error={query.error} />

  if (!query.isPending && rows.length === 0 && paging.page === 1) {
    return <AdminEmpty icon={emptyIcon} title={emptyTitle} description={emptyDescription} />
  }

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      {/* One scroll area for both axes: a second, sideways-only one inside
          it would catch trackpad swipes that start slightly diagonal.
          `overscroll-auto` undoes the Console-wide `overscroll-behavior:
          none` on overflow classes: a table inside a scrolling pane (Usage)
          has nothing to scroll itself and must pass the wheel on. */}
      <div
        className={cn(
          'min-h-0 flex-1 overflow-auto overscroll-auto transition-opacity',
          query.isPlaceholderData && 'opacity-60',
        )}
      >
        <Table withScrollContainer={false}>
          <TableHeader>
            <TableRow className="border-0 hover:bg-transparent">
              {selection ? (
                <TableHead className={cn(HEAD_CLASSNAME, CHECKBOX_CELL_CLASSNAME)}>
                  <Checkbox
                    aria-label="Select every row on this page"
                    checked={allPicked ? true : pickedRows.length > 0 ? 'indeterminate' : false}
                    disabled={rows.length === 0}
                    onCheckedChange={() =>
                      selection.onChange(allPicked ? [] : rows.map((row) => row.$id))
                    }
                  />
                </TableHead>
              ) : null}
              {columns.map((column) => (
                <TableHead
                  key={column.key}
                  className={cn(HEAD_CLASSNAME, column.className)}
                >
                  {column.header}
                </TableHead>
              ))}
              {hasActions ? (
                <TableHead
                  className={cn(
                    HEAD_CLASSNAME,
                    STICKY_END_CLASSNAME,
                    'z-20 shadow-[inset_1px_0_0_var(--border),inset_0_-1px_0_var(--border)]',
                    rowActionsClassName,
                  )}
                />
              ) : null}
            </TableRow>
          </TableHeader>
          <TableBody>
            {query.isPending
              ? <SkeletonRows columns={columns.length + (hasActions ? 1 : 0) + (selection ? 1 : 0)} />
              : rows.map((row, index) => {
                const menu = rowMenu?.(row) ?? null
                return (
                <AdminContextMenu key={row.$id} menu={menu}>
                  <TableRow
                    data-state={
                      row.$id === selectedId || picked.has(row.$id) ? 'selected' : undefined
                    }
                    onClick={onRowClick ? () => onRowClick(row) : undefined}
                    className={cn('group/row', onRowClick && 'cursor-pointer')}
                  >
                    {selection ? (
                      <TableCell
                        className={cn('px-4 py-3 align-middle', CHECKBOX_CELL_CLASSNAME)}
                        onClick={(event) => {
                          event.stopPropagation()
                          pick(index, event.shiftKey)
                        }}
                      >
                        <Checkbox
                          aria-label="Select row"
                          checked={picked.has(row.$id)}
                          onClick={(event) => {
                            // Picked here rather than by the checkbox, so
                            // Shift picks a range.
                            event.preventDefault()
                            event.stopPropagation()
                            pick(index, event.shiftKey)
                          }}
                        />
                      </TableCell>
                    ) : null}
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
                    {hasActions ? (
                      <TableCell
                        className={cn(
                          'px-4 py-3 text-end',
                          STICKY_END_CLASSNAME,
                          // Takes the row's hover and selected shade.
                          "before:pointer-events-none before:absolute before:inset-0 before:content-[''] group-hover/row:before:bg-muted/50 group-data-[state=selected]/row:before:bg-muted",
                        )}
                        onClick={(event) => event.stopPropagation()}
                      >
                        <div className="relative flex items-center justify-end gap-0.5">
                          {rowActions?.(row)}
                          {menu ? <AdminRowMenu menu={menu} /> : null}
                        </div>
                      </TableCell>
                    ) : null}
                  </TableRow>
                </AdminContextMenu>
                )
              })}
          </TableBody>
        </Table>
      </div>
      {/* The bar keeps its place while the first page loads; its controls
          appear once the count is known instead of moving when it arrives. */}
      <div className="h-[54px] shrink-0 border-t border-border bg-background px-4">
        {query.data ? (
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
        ) : null}
      </div>
      {selection && pickedRows.length > 0 ? (
        <div className="fixed bottom-4 start-1/2 z-50 -translate-x-1/2">
          <div
            role="toolbar"
            aria-label="Bulk actions"
            className="mx-auto flex min-w-[400px] items-center justify-between gap-3 rounded-lg border border-border bg-background px-6 py-3"
          >
            <Badge variant="secondary" className="h-6 px-2.5">
              {pickedRows.length}{' '}
              {pickedRows.length === 1 && itemLabel.endsWith('s') ? itemLabel.slice(0, -1) : itemLabel}{' '}
              selected
            </Badge>
            <div className="flex items-center gap-2">
              <Button
                variant="ghost"
                size="sm"
                className="h-8 text-xs"
                onClick={() => selection.onChange([])}
              >
                Cancel
              </Button>
              {selection.bar(pickedRows)}
            </div>
          </div>
        </div>
      ) : null}
    </div>
  )
}

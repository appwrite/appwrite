import { useEffect, useMemo, useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { getRouteApi } from '@tanstack/react-router'
import { useInfiniteQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { AlertTriangle } from 'lucide-react'
import {
  ISSUES_DEFAULT_QUERY,
  ISSUES_NO_FILTERS_QUERY,
  issueListFilter,
  issuesInfiniteQueryOptions,
  useDeleteIssue,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import {
  errorIssuesFilterColumns,
  mapToQueryParam,
  queryParamToMap,
  encodeSort,
  MIN_SEARCH_LENGTH,
  type CompactFilterKey,
} from '@/lib/table-filters'
import { canWriteErrors } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { FiltersPopover } from '@/components/global/shared/FiltersPopover'
import { SortPopover } from '@/components/global/shared/SortPopover'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useT } from '@/lib/i18n/translate'
import { ServiceHeader } from '../shared/ServiceHeader'
import { EventsChart } from './_components/EventsChart'
import { errorsTabs } from './_components/errors-tabs'
import { IssueStatusBadge, LevelBadge } from './_components/IssueBadges'
import { IssueContextMenu, IssueRowMenu } from './_components/IssueContextMenu'

const routeApi = getRouteApi('/_public/projects/$projectId/errors/')

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

const SORT_OPTIONS = [
  { id: 'lastSeen', label: 'Last seen' },
  { id: 'firstSeen', label: 'First seen' },
  { id: 'count', label: 'Events' },
  { id: 'userCount', label: 'Users' },
]

/** The project's issues: errors grouped by what raised them. */
export function View() {
  const t = useT()
  const { projectId } = routeApi.useParams()
  const search = routeApi.useSearch()
  const navigate = routeApi.useNavigate()
  const filter = useMemo(() => issueListFilter(search), [search])
  const filterMap = useMemo(
    () => queryParamToMap(search.query ?? ISSUES_DEFAULT_QUERY),
    [search.query],
  )
  const [searchInput, setSearchInput] = useState(search.search ?? '')
  const [filtersOpen, setFiltersOpen] = useState(false)
  const [sortOpen, setSortOpen] = useState(false)
  const [deleting, setDeleting] = useState<Models.ErrorIssue | null>(null)

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteErrors(access, features)
  const remove = useDeleteIssue(projectId)

  const {
    data,
    isLoading,
    refetch,
    isRefetching,
    hasNextPage,
    fetchNextPage,
    isFetchingNextPage,
    isFetchNextPageError,
  } = useInfiniteQuery(issuesInfiniteQueryOptions(projectId, filter))
  const issues = useMemo(
    () => data?.pages.flatMap((page) => page.issues) ?? [],
    [data],
  )
  const total = data?.pages[0]?.total ?? 0

  // Leaves the link alone until the input settles on a usable search.
  useEffect(() => {
    const timeout = setTimeout(() => {
      const next = searchInput.trim()
      if (next === (search.search ?? '')) return
      if (next.length > 0 && next.length < MIN_SEARCH_LENGTH) return
      void navigate({
        search: (prev) => ({ ...prev, search: next || undefined }),
        replace: true,
      })
    }, 300)
    return () => clearTimeout(timeout)
  }, [searchInput, search.search, navigate])

  const setQuery = (map: Map<CompactFilterKey, string>) =>
    void navigate({
      search: (prev) => ({
        ...prev,
        query: mapToQueryParam(map) || ISSUES_NO_FILTERS_QUERY,
      }),
      replace: true,
    })

  const openIssue = (issue: Models.ErrorIssue) =>
    void navigate({
      to: '/projects/$projectId/errors/$issueId',
      params: { projectId, issueId: issue.$id },
    })

  const deleteIssue = () => {
    if (!deleting) return
    remove.mutate(deleting.$id, {
      onSuccess: () => {
        toast.success(t('Issue deleted'))
        setDeleting(null)
      },
      onError: (error) => toast.error(getErrorMessage(error)),
    })
  }

  const filtered = !!filter.search || filterMap.size > 0
  // Untouched, the list holds only unresolved issues; an empty one does not mean none exist.
  const onDefault = !filter.search && search.query === undefined

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={t('Errors')}
        tabs={errorsTabs(t, projectId)}
        activeTab="issues"
        searchPlaceholder={t('Search issues...')}
        searchValue={searchInput}
        onSearchChange={setSearchInput}
        filterTrigger={
          <FiltersPopover
            open={filtersOpen}
            onOpenChange={setFiltersOpen}
            columns={errorIssuesFilterColumns}
            filterMap={filterMap}
            onRemoveFilter={(key) => {
              const next = new Map(filterMap)
              next.delete(key)
              setQuery(next)
            }}
            onClearAll={() => {
              setQuery(new Map())
              setFiltersOpen(false)
            }}
            onApplyFilter={(key, query, replaceKey) => {
              const next = new Map(filterMap)
              if (replaceKey) next.delete(replaceKey)
              next.set(key, query)
              setQuery(next)
            }}
            resourceLabel={t('issues')}
            filterScope="errors.issues"
            onApplyQuery={(query, sort) =>
              void navigate({
                search: (prev) => ({ ...prev, query, sort }),
                replace: true,
              })
            }
            teamId={project?.teamId}
          />
        }
        rightContent={
          <SortPopover
            open={sortOpen}
            onOpenChange={setSortOpen}
            options={SORT_OPTIONS}
            sortBy={filter.sort}
            sortOrder={filter.order}
            onSortChange={(sortBy, sortOrder) =>
              void navigate({
                search: (prev) => ({
                  ...prev,
                  sort:
                    sortBy === 'lastSeen' && sortOrder === 'desc'
                      ? undefined
                      : encodeSort(sortBy, sortOrder),
                }),
                replace: true,
              })
            }
          />
        }
        showRefresh
        onRefresh={() => void refetch()}
        isRefreshing={isRefetching}
        fullWidthBorder
      />

      <div className="mx-auto w-full max-w-7xl flex-1 space-y-6 px-4 pb-6 pt-5 sm:px-6">
        <EventsChart projectId={projectId} />

        {isLoading && issues.length === 0 ? null : issues.length > 0 ? (
          <div className="space-y-4">
            <div className="rounded-lg border border-border bg-card overflow-hidden">
              <Table>
                <TableHeader>
                  <TableRow className="hover:bg-transparent border-b border-border">
                    <TableHead className={HEAD_CLASS}>{t('Issue')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Level')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
                    <TableHead className={`${HEAD_CLASS} text-end`}>
                      {t('Events')}
                    </TableHead>
                    <TableHead className={`${HEAD_CLASS} text-end`}>
                      {t('Users')}
                    </TableHead>
                    <TableHead className={`${HEAD_CLASS} text-end`}>
                      {t('Last seen')}
                    </TableHead>
                    <TableHead className={`${HEAD_CLASS} w-[64px]`} />
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {issues.map((issue) => (
                    <IssueContextMenu
                      key={issue.$id}
                      projectId={projectId}
                      issue={issue}
                      onDelete={setDeleting}
                      readOnly={!canWrite}
                    >
                      <TableRow
                        tabIndex={0}
                        className="cursor-pointer"
                        onClick={() => openIssue(issue)}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter') openIssue(issue)
                        }}
                      >
                        <TableCell className="max-w-[420px] px-4 py-3">
                          <p className="truncate text-[13px] font-medium text-foreground">
                            {issue.title || t('Untitled issue')}
                          </p>
                          <p className="truncate font-mono text-[12px] text-muted-foreground">
                            {issue.culprit || issue.$id}
                          </p>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <LevelBadge level={issue.level} />
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <IssueStatusBadge
                            status={issue.status}
                            substatus={issue.substatus}
                          />
                        </TableCell>
                        <TableCell className="px-4 py-3 text-end text-[13px] tabular-nums text-muted-foreground">
                          {issue.count.toLocaleString()}
                        </TableCell>
                        <TableCell className="px-4 py-3 text-end text-[13px] tabular-nums text-muted-foreground">
                          {issue.userCount.toLocaleString()}
                        </TableCell>
                        <TableCell className="px-4 py-3 text-end">
                          <DateTooltip
                            date={issue.lastSeen}
                            className="text-[13px] text-muted-foreground"
                          />
                        </TableCell>
                        <TableCell className="px-4 py-3 text-right">
                          <IssueRowMenu
                            projectId={projectId}
                            issue={issue}
                            onDelete={setDeleting}
                            readOnly={!canWrite}
                          />
                        </TableCell>
                      </TableRow>
                    </IssueContextMenu>
                  ))}
                </TableBody>
              </Table>
            </div>
            <div className="flex flex-col items-center gap-2">
              <p className="text-[12px] text-muted-foreground tabular-nums">
                {`${issues.length.toLocaleString()} / ${total.toLocaleString()} ${t('issues')}`}
              </p>
              {isFetchNextPageError ? (
                <p className="text-[12px] text-destructive">
                  {t('Loading more failed. Try again.')}
                </p>
              ) : null}
              {hasNextPage ? (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-8 text-[12px]"
                  disabled={isFetchingNextPage}
                  onClick={() => void fetchNextPage()}
                >
                  {t('Load more')}
                </Button>
              ) : null}
            </div>
          </div>
        ) : (
          <EmptyState
            icon={AlertTriangle}
            title={
              onDefault
                ? t('No unresolved issues')
                : filtered
                  ? t('No issues match your filters')
                  : t('No issues yet')
            }
            description={
              onDefault
                ? t(
                    'New errors your apps report through an Appwrite SDK appear here. Resolved, ignored and muted issues are under the status filter.',
                  )
                : filtered
                  ? t('Try adjusting or clearing filters.')
                  : t(
                      'Errors your apps report through an Appwrite SDK will appear here.',
                    )
            }
            isEmpty={!filtered}
            hasFilters={filtered}
            variant="card"
          />
        )}
      </div>

      <ConfirmActionDialog
        open={!!deleting}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
        title={t('Delete issue')}
        description={t(
          'Are you sure you want to delete this issue? This action cannot be undone.',
        )}
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={deleteIssue}
        isConfirming={remove.isPending}
      />
    </div>
  )
}

import { useEffect, useMemo, useState } from 'react'
import { keepPreviousData, useInfiniteQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Bell, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import type { Alert } from '@/lib/appwrite/monitors'
import {
  COMPARATORS,
  metricDefinition,
  formatLength,
  formatMetricValue,
  thresholdRatio,
} from '@/lib/alerts/metrics'
import { escalationState } from '@/lib/alerts/escalation'
import { formatLatency, resultLabel } from '@/lib/alerts/probes'
import {
  alertLength,
  barWidths,
  groupAlertsByDay,
  type AlertDay,
} from '@/lib/alerts/timeline'
import { useLocalizedDateFormat } from '@/lib/i18n/use-localized-date-format'
import { alertsInfiniteQueryOptions, fetchAlert } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { AlertDelivery } from '../_components/AlertDelivery'
import { AlertDrawer, acknowledgedBy } from './AlertDrawer'
import { AlertContextMenu } from './AlertContextMenu'

type Filter = 'all' | Alert['status']

const FILTERS: { value: Filter; label: string }[] = [
  { value: 'all', label: 'All' },
  { value: 'firing', label: 'Firing' },
  { value: 'resolved', label: 'Resolved' },
]

/** `Outbound bandwidth > 10 GB`: the condition the alert fired on, or what a probe's check found. */
export function alertCondition(
  alert: Alert,
  t: (text: string) => string,
): string {
  if (!alert.metric) {
    return alert.result ? t(resultLabel(alert.result)) : '-'
  }
  const symbol =
    COMPARATORS.find((entry) => entry.value === alert.comparator)?.symbol ??
    alert.comparator
  return `${t(metricDefinition(alert.metric).label)} ${symbol} ${formatMetricValue(alert.metric, alert.threshold)}`
}

/** A reading of the alert: the metric's value, or a probe's latency. */
export function formatAlertValue(alert: Alert, value: number): string {
  return alert.metric
    ? formatMetricValue(alert.metric, value)
    : formatLatency(value)
}

/** How far over its threshold the alert peaked; null for probes, which have none. */
export function alertRatio(alert: Alert): string | null {
  return alert.comparator
    ? thresholdRatio({
        comparator: alert.comparator,
        threshold: alert.threshold,
        value: alert.peak,
      })
    : null
}

interface AlertHistoryProps {
  projectId: string
  /** The alert whose drawer is open, as the page link names it. */
  openAlertId?: string
  /** Opens an alert's drawer, or closes it with `undefined`. */
  onOpenAlertChange: (alertId: string | undefined) => void
}

/** Every alert the project's monitors raised, newest first, as a feed grouped by day. */
export function AlertHistory({
  projectId,
  openAlertId,
  onOpenAlertChange,
}: AlertHistoryProps) {
  const t = useT()
  const [filter, setFilter] = useState<Filter>('all')
  // Switching filters keeps the current feed on screen until the next one arrives.
  const {
    data,
    isLoading,
    hasNextPage,
    fetchNextPage,
    isFetchingNextPage,
    isFetchNextPageError,
  } = useInfiniteQuery({
    ...alertsInfiniteQueryOptions(projectId, {
      status: filter === 'all' ? undefined : filter,
    }),
    placeholderData: keepPreviousData,
  })
  const alerts = useMemo(
    () => data?.pages.flatMap((page) => page.alerts) ?? [],
    [data],
  )
  // One clock for the whole feed, so ongoing bars and day labels agree.
  const now = useMemo(() => (data ? Date.now() : 0), [data])
  const days = useMemo(() => groupAlertsByDay(alerts, now), [alerts, now])
  const widths = useMemo(() => barWidths(alerts, now), [alerts, now])
  const { formatDateTime } = useLocalizedDateFormat()
  const dayLabel = (day: AlertDay<Alert>) =>
    day.daysAgo === 0
      ? t('Today')
      : day.daysAgo === 1
        ? t('Yesterday')
        : formatDateTime(day.date, {
            weekday: 'short',
            day: 'numeric',
            month: 'short',
            ...(day.date.getFullYear() !== new Date(now).getFullYear()
              ? { year: 'numeric' }
              : {}),
          })
  // The link names the open alert, so it can be shared; the drawer shows it once
  // its document is here, and keeps it on screen while it closes.
  const [selected, setSelected] = useState<Alert | null>(null)
  const drawerOpen = !!openAlertId && selected?.$id === openAlertId

  useEffect(() => {
    if (!openAlertId || selected?.$id === openAlertId) return
    const listed = alerts.find((alert) => alert.$id === openAlertId)
    if (listed) {
      setSelected(listed)
      return
    }
    // Fetched on its own: a linked alert can be beyond the first page or the filter.
    let current = true
    fetchAlert(projectId, openAlertId).then(
      (alert) => {
        if (current) setSelected(alert)
      },
      (err: Error) => {
        if (!current) return
        toast.error(getErrorMessage(err, t('Alert not found')))
        onOpenAlertChange(undefined)
      },
    )
    return () => {
      current = false
    }
  }, [openAlertId, selected, alerts, onOpenAlertChange, projectId, t])

  const handleOpen = (alert: Alert) =>
    openDialogAfterOverlayCloses(() => {
      setSelected(alert)
      onOpenAlertChange(alert.$id)
    })

  return (
    <div>
      <div
        role="tablist"
        aria-label={t('Filter alerts')}
        className="mb-4 flex flex-wrap gap-1.5"
      >
        {FILTERS.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            role="tab"
            aria-selected={filter === value}
            onClick={() => setFilter(value)}
            className={cn(
              'inline-flex h-8 items-center gap-1.5 rounded-md border px-3 text-[12px] font-medium transition-colors',
              filter === value
                ? 'border-foreground/20 bg-accent text-foreground'
                : 'border-border text-muted-foreground hover:text-foreground',
            )}
          >
            {t(label)}
          </button>
        ))}
      </div>

      {isLoading ? (
        <div className="flex h-64 items-center justify-center">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" />
        </div>
      ) : alerts.length === 0 ? (
        filter === 'all' ? (
          <div className="rounded-lg border border-dashed border-border px-6 py-12 text-center">
            <Bell className="mx-auto h-6 w-6 text-muted-foreground" />
            <p className="mt-3 text-[14px] font-medium text-foreground">
              {t('No alerts yet')}
            </p>
            <p className="mx-auto mt-1 max-w-sm text-[13px] text-muted-foreground">
              {t(
                'A monitor raises an alert when its rules hold or its check fails, and resolves it when they recover.',
              )}
            </p>
            <Link
              to="/projects/$projectId/monitors"
              params={{ projectId }}
              search={{}}
              className="mt-3 inline-block text-[13px] font-medium text-foreground underline underline-offset-4"
            >
              {t('View monitors')}
            </Link>
          </div>
        ) : (
          <EmptyState icon={Bell} hasFilters variant="card" />
        )
      ) : (
        <div className="space-y-6">
          {days.map((day) => (
            <section key={day.key} aria-label={dayLabel(day)}>
              <div className="mb-1 flex items-center gap-3">
                <h3 className="text-[12px] font-medium text-muted-foreground">
                  {dayLabel(day)}
                </h3>
                <span className="h-px flex-1 bg-border" />
              </div>
              <ol>
                {day.alerts.map((alert) => (
                  <AlertEntry
                    key={alert.$id}
                    projectId={projectId}
                    alert={alert}
                    now={now}
                    width={widths.get(alert) ?? 0}
                    time={formatDateTime(new Date(alert.$createdAt), {
                      hour: '2-digit',
                      minute: '2-digit',
                    })}
                    onOpen={() => handleOpen(alert)}
                  />
                ))}
              </ol>
            </section>
          ))}
          {hasNextPage ? (
            <div className="flex flex-col items-center gap-2">
              {isFetchNextPageError ? (
                <p className="text-[12px] text-destructive">
                  {t('Loading more failed. Try again.')}
                </p>
              ) : null}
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
            </div>
          ) : null}
        </div>
      )}

      <AlertDelivery projectId={projectId} />

      <AlertDrawer
        projectId={projectId}
        open={drawerOpen}
        onOpenChange={(open) => {
          if (!open) onOpenAlertChange(undefined)
        }}
        alert={selected}
        onAlertChange={setSelected}
      />
    </div>
  )
}

interface AlertEntryProps {
  projectId: string
  alert: Alert
  now: number
  /** Bar width in percent of the track, on the feed's shared scale. */
  width: number
  time: string
  onOpen: () => void
}

/** One alert in the feed: when it started, how long it fired, and how far it went. */
function AlertEntry({
  projectId,
  alert,
  now,
  width,
  time,
  onOpen,
}: AlertEntryProps) {
  const t = useT()
  const firing = alert.status === 'firing'
  const ratio = alertRatio(alert)
  const length = formatLength(alertLength(alert, now))
  return (
    <AlertContextMenu projectId={projectId} alert={alert} onOpen={onOpen}>
      <li>
        <button
          type="button"
          onClick={onOpen}
          className="grid w-full grid-cols-[60px_10px_minmax(0,1fr)] items-start gap-x-3 rounded-md px-2 py-2.5 text-start transition-colors hover:bg-accent/40 focus-visible:bg-accent/40 focus-visible:outline-none sm:grid-cols-[68px_10px_minmax(0,1fr)_minmax(120px,200px)]"
        >
          <span className="whitespace-nowrap pt-px text-[12px] tabular-nums text-muted-foreground">
            {time}
          </span>
          <span
            aria-hidden
            className={cn(
              'mt-[5px] h-2.5 w-2.5 rounded-full',
              firing
                ? 'bg-red-500'
                : 'border-[1.5px] border-emerald-500 dark:border-emerald-400',
            )}
          />
          <span className="min-w-0">
            <span className="flex items-baseline gap-2">
              <span className="truncate text-[13px] font-medium text-foreground">
                {alert.name}
              </span>
              <span
                className={cn(
                  'shrink-0 text-[11px] font-medium',
                  firing
                    ? 'text-red-600 dark:text-red-400'
                    : 'text-emerald-700 dark:text-emerald-400',
                )}
              >
                {firing ? t('Firing') : t('Resolved')}
              </span>
              {firing && alert.acknowledgedAt && (
                <span className="shrink-0 truncate text-[11px] text-muted-foreground">
                  {acknowledgedBy(alert, t)}
                </span>
              )}
              {escalationState(alert) === 'waiting' && (
                <span className="shrink-0 truncate text-[11px] text-muted-foreground">
                  {t('Escalating')}
                </span>
              )}
            </span>
            <span className="mt-0.5 flex flex-wrap text-[12px] text-muted-foreground sm:block sm:truncate">
              {/* Each part stays whole with the dot after it, so a narrow screen wraps between parts. */}
              {[
                alertCondition(alert, t),
                <>
                  {alert.metric ? t('peak') : t('peak latency')}{' '}
                  <span
                    className={cn(firing && 'text-red-600 dark:text-red-400')}
                  >
                    {formatAlertValue(alert, alert.peak)}
                    {ratio ? ` (${ratio})` : ''}
                  </span>
                </>,
                t('{count} sent').replace(
                  '{count}',
                  String(alert.notifications),
                ),
                firing ? t('ongoing') : length,
              ].map((part, index, parts) => (
                <span
                  key={index}
                  className={cn(
                    'whitespace-nowrap',
                    index === parts.length - 1 && 'sm:hidden',
                  )}
                >
                  {part}
                  {index < parts.length - 1 && (
                    <span
                      className={cn(
                        'mx-1.5',
                        index === parts.length - 2 && 'sm:hidden',
                      )}
                    >
                      ·
                    </span>
                  )}
                </span>
              ))}
            </span>
          </span>
          <span className="hidden items-center gap-2 pt-1 sm:flex">
            <span className="h-1.5 flex-1 overflow-hidden rounded-full bg-muted rtl:-scale-x-100">
              <span
                className={cn(
                  'block h-full rounded-full',
                  firing
                    ? 'bg-gradient-to-r from-red-500 from-50% to-red-500/15'
                    : 'bg-foreground/35',
                )}
                style={{ width: `${width}%` }}
              />
            </span>
            <span
              className={cn(
                'w-20 shrink-0 whitespace-nowrap text-end text-[12px] tabular-nums',
                firing
                  ? 'text-red-600 dark:text-red-400'
                  : 'text-muted-foreground',
              )}
            >
              {firing ? t('ongoing') : length}
            </span>
          </span>
        </button>
      </li>
    </AlertContextMenu>
  )
}

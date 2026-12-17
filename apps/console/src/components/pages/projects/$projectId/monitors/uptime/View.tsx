import { useMemo, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { AlertCircle, Globe } from 'lucide-react'
import type { DateRange } from 'react-day-picker'
import { DateRangePicker } from '@/components/global/shared/DateRangePicker'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useNow } from '@/hooks/use-now'
import {
  formatLatency,
  isProbeType,
  probeTarget,
  resultLabel,
} from '@/lib/alerts/probes'
import {
  UPTIME_TARGETS,
  checkUptime,
  errorBudget,
  formatDowntime,
  formatTarget,
  formatUptime,
  uptimeBuckets,
  uptimeTotals,
  type CheckUptime,
  type UptimeBucket,
} from '@/lib/alerts/uptime'
import type { Alert, ParsedMonitor } from '@/lib/appwrite/monitors'
import { useI18n } from '@/lib/i18n'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import {
  monitorsQueryOptions,
  uptimeAlertsQueryOptions,
} from '@/lib/react-query/hooks'
import {
  ANALYTICS_DATE_RANGE_PRESET_GROUPS,
  getUsageDateRangePresetByValue,
} from '@/lib/usage/usage-date-range-presets'
import { resolveUsageDateBounds } from '@/lib/usage/usage-date-range'
import { cn } from '@/lib/utils'
import {
  OverviewStatTiles,
  type OverviewStatTile,
} from '../../shared/OverviewStatTiles'
import { SettingsCard } from '../$monitorId/settings/Card'
import { MONITOR_TYPES } from '../ProbeFields'
import { ruleState, type RuleState } from '../StatusPill'
import { UptimeBars, UptimeLegend } from './_components/UptimeBars'

const DAY = 86_400_000

/** Checks and alerts are read again this often while the tab is open. */
const REFRESH_MS = 60_000

/** The period the tab opens on, which the route loads with the page. */
const DEFAULT_PRESET = '30d'

/**
 * Days before a certificate expires from which a row warns about it. Cloud
 * certificates last 30 days and renew from about ten days out, Let's Encrypt
 * from thirty, so one this close has missed its renewal, as Appwrite's own
 * renewal checks count it.
 */
const CERTIFICATE_WARNING_DAYS = 7

export function defaultUptimeRange(): { from: Date; to: Date } {
  return getUsageDateRangePresetByValue(DEFAULT_PRESET)!.getRange()
}

/** One endpoint check with what its alerts add up to. */
interface Row {
  monitor: ParsedMonitor
  state: RuleState
  uptime: CheckUptime
  buckets: UptimeBucket[]
}

const ROW_ORDER: Record<RuleState, number> = {
  firing: 0,
  ok: 1,
  pending: 2,
  paused: 3,
}

/**
 * How reliable the project's endpoints were over a period, as bottom lines:
 * whether they are up now, their uptime against a target, the downtime that
 * target still allows, and their incidents. Every figure comes from the
 * checks' alerts: an endpoint was down while its alert was open.
 */
export function View({
  projectId,
  target,
  onTargetChange,
}: {
  projectId: string
  /** The SLA target, as a ratio. */
  target: number
  onTargetChange: (target: number) => void
}) {
  const t = useT()
  const { language } = useI18n()
  const navigate = useNavigate()
  const now = useNow(30_000)
  const [dateRange, setDateRange] = useState<DateRange | undefined>(
    defaultUptimeRange,
  )
  const { from, to } = resolveUsageDateBounds(dateRange)

  const monitorsQuery = useQuery({
    ...monitorsQueryOptions(projectId),
    refetchInterval: REFRESH_MS,
  })
  const alertsQuery = useQuery({
    ...uptimeAlertsQueryOptions(projectId, from, to),
    refetchInterval: REFRESH_MS,
  })

  const checks = useMemo(
    () =>
      (monitorsQuery.data?.monitors ?? []).filter((monitor) =>
        isProbeType(monitor.type),
      ),
    [monitorsQuery.data],
  )

  const start = from.getTime()
  const end = to.getTime()
  // The bars stop at now, so a period running to midnight does not end in empty ones.
  const barsEnd = Math.max(start, Math.min(end, now))
  const rows = useMemo<Row[]>(() => {
    const byMonitor = new Map<string, Alert[]>()
    for (const alert of alertsQuery.data ?? []) {
      const list = byMonitor.get(alert.monitorId) ?? []
      list.push(alert)
      byMonitor.set(alert.monitorId, list)
    }
    return checks
      .map((monitor) => {
        const uptime = checkUptime(
          byMonitor.get(monitor.$id) ?? [],
          Date.parse(monitor.$createdAt),
          start,
          end,
          now,
        )
        return {
          monitor,
          state: ruleState(monitor),
          uptime,
          buckets: uptimeBuckets([uptime], start, barsEnd, now),
        }
      })
      .sort(
        (a, b) =>
          ROW_ORDER[a.state] - ROW_ORDER[b.state] ||
          (a.uptime.uptime ?? 1) - (b.uptime.uptime ?? 1) ||
          a.monitor.name.localeCompare(b.monitor.name),
      )
  }, [alertsQuery.data, checks, start, end, barsEnd, now])

  // Paused checks raise no alerts, so counting them would only flatter the totals.
  const active = useMemo(
    () => rows.filter((row) => row.state !== 'paused'),
    [rows],
  )
  const measured = useMemo(() => active.map((row) => row.uptime), [active])
  const totals = uptimeTotals(measured)
  const budget = errorBudget(target, totals.observed, totals.downtime)
  const buckets = useMemo(
    () => uptimeBuckets(measured, start, barsEnd, now),
    [measured, start, barsEnd, now],
  )
  const earliest = checks.reduce<number | null>(
    (first, monitor) =>
      Math.min(first ?? Infinity, Date.parse(monitor.$createdAt)),
    null,
  )

  if (checks.length === 0) {
    return (
      <UptimeEmptyState
        onCreate={() =>
          void navigate({
            to: '/projects/$projectId/monitors',
            params: { projectId },
            search: { probe: 'http' },
          })
        }
      />
    )
  }

  const hasData = alertsQuery.data !== undefined
  const refreshing = alertsQuery.isPlaceholderData

  return (
    <div className="w-full min-w-0 space-y-6">
      <section className="relative overflow-hidden rounded-xl border border-border bg-card/50">
        <StatusGlow rows={active} />
        <div className="relative flex flex-col gap-4 px-6 pt-5 sm:flex-row sm:items-start sm:justify-between">
          <StatusLine rows={active} paused={rows.length - active.length} />
          <div className="flex shrink-0 flex-wrap items-center gap-2">
            <Select
              value={String(target)}
              onValueChange={(value) => onTargetChange(Number(value))}
            >
              <SelectTrigger
                size="sm"
                aria-label={t('Uptime target')}
                className="h-9 gap-1.5 text-[13px]"
              >
                <span className="text-muted-foreground">{t('Target')}</span>
                <SelectValue />
              </SelectTrigger>
              <SelectContent align="end">
                {UPTIME_TARGETS.map((option) => (
                  <SelectItem key={option} value={String(option)}>
                    {formatTarget(option)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <DateRangePicker
              dateRange={dateRange}
              onDateRangeChange={setDateRange}
              presetGroups={ANALYTICS_DATE_RANGE_PRESET_GROUPS}
              presetContext={
                earliest === null ? undefined : { since: new Date(earliest) }
              }
            />
          </div>
        </div>

        {alertsQuery.isError && !hasData ? (
          <LoadError onRetry={() => void alertsQuery.refetch()} />
        ) : (
          <div
            className={cn(
              'relative transition-opacity',
              refreshing && 'opacity-60',
            )}
          >
            <div className="grid gap-6 px-6 pb-6 pt-5 lg:grid-cols-[minmax(0,1fr)_340px] lg:items-end">
              <div className="min-w-0">
                <p className="text-[13px] text-muted-foreground">
                  {t('Uptime')}
                </p>
                <div className="mt-1.5 flex flex-wrap items-center gap-x-4 gap-y-2">
                  <span
                    className={cn(
                      'text-[56px] font-semibold leading-none tracking-tight tabular-nums text-foreground',
                      FORCE_LTR_CLASS,
                    )}
                  >
                    {hasData && totals.uptime !== null
                      ? formatUptime(totals.uptime)
                      : '-'}
                  </span>
                  {hasData && totals.uptime !== null && (
                    <Badge
                      variant={totals.uptime >= target ? 'success' : 'error'}
                      className="h-6 text-[12px]"
                    >
                      {(totals.uptime >= target
                        ? t('Meets {target} target')
                        : t('Below {target} target')
                      ).replace('{target}', formatTarget(target))}
                    </Badge>
                  )}
                </div>
              </div>
              <BudgetPanel
                target={target}
                allowed={budget.allowed}
                remaining={budget.remaining}
                spent={budget.spent}
                ready={hasData && totals.observed > 0}
              />
            </div>

            <div className="px-6 pb-5">
              <UptimeBars
                buckets={buckets}
                showAffected
                className="h-11"
                label={
                  totals.uptime === null
                    ? t('Uptime')
                    : `${t('Uptime')} ${formatUptime(totals.uptime)}`
                }
              />
              {/* Left to right like the bars above, in every language. */}
              <div
                className={cn(
                  'mt-2.5 flex items-center justify-between gap-4 text-[11px] text-muted-foreground',
                  FORCE_LTR_CLASS,
                )}
              >
                <span dir="auto" className="tabular-nums">
                  {periodEdge(from, end - start)}
                </span>
                <UptimeLegend className="hidden sm:flex" />
                <span dir="auto" className="tabular-nums">
                  {end >= now ? t('Now') : periodEdge(to, end - start)}
                </span>
              </div>
            </div>
          </div>
        )}
      </section>

      {hasData && (
        <OverviewStatTiles
          className={cn('transition-opacity', refreshing && 'opacity-60')}
          items={statTiles(totals, t, language)}
        />
      )}

      <SettingsCard
        title={t('Endpoints')}
        description={t(
          'Uptime of each endpoint check over the selected period. Select one to see its alerts.',
        )}
        flush
      >
        <ul
          className={cn(
            'divide-y divide-border transition-opacity',
            refreshing && 'opacity-60',
          )}
        >
          {rows.map((row) => (
            <EndpointRow
              key={row.monitor.$id}
              projectId={projectId}
              row={row}
              target={target}
              now={now}
              ready={hasData}
            />
          ))}
        </ul>
      </SettingsCard>

      <p className="text-[12px] leading-relaxed text-muted-foreground">
        {t(
          'An endpoint counts as down from the check that fired its alert until the check that resolved it. Time before a check was created is not counted, and paused checks are left out of the totals.',
        )}
      </p>
    </div>
  )
}

/** `Nov 12, 2026`, with the time for periods shorter than a few days. */
function periodEdge(date: Date, span: number): string {
  return formatLocalizedDate(
    date,
    span <= 3 * DAY ? 'MMM d, HH:mm' : 'MMM d, yyyy',
  )
}

/**
 * A faint wash of the status color in the card's corner: green while every
 * endpoint is up, red while one is down.
 */
function StatusGlow({ rows }: { rows: Row[] }) {
  if (rows.length === 0 || rows.every((row) => row.state === 'pending')) {
    return null
  }
  const down = rows.some((row) => row.state === 'firing')
  return (
    <div
      aria-hidden
      // Lighter on a light card, where the same tint reads stronger.
      className="pointer-events-none absolute inset-0 [--glow:3.5%] dark:[--glow:5%]"
      style={{
        backgroundImage: `radial-gradient(55% 45% at 0% 0%, color-mix(in oklab, ${down ? 'var(--color-red-500)' : 'var(--color-emerald-500)'} var(--glow), transparent), transparent)`,
      }}
    />
  )
}

/** Whether the endpoints are up right now, and when they were last checked. */
function StatusLine({ rows, paused }: { rows: Row[]; paused: number }) {
  const t = useT()
  const down = rows.filter((row) => row.state === 'firing')
  const waiting = rows.every((row) => row.state === 'pending')
  const lastChecked = rows
    .map((row) => row.monitor.evaluatedAt)
    .filter((value): value is string => !!value)
    .sort()
    .at(-1)

  const headline =
    rows.length === 0
      ? t('All endpoint checks are paused')
      : down.length === 1
        ? t('{name} is down').replace('{name}', down[0].monitor.name)
        : down.length > 1
          ? t('{count} of {total} endpoints are down')
              .replace('{count}', String(down.length))
              .replace('{total}', String(rows.length))
          : waiting
            ? t('Waiting for the first checks')
            : t('All endpoints are up')
  const tone =
    down.length > 0 ? 'down' : waiting || rows.length === 0 ? 'idle' : 'up'

  return (
    <div className="flex min-w-0 items-center gap-3">
      <span aria-hidden className="relative flex h-3 w-3 shrink-0">
        {tone !== 'idle' && (
          <span
            className={cn(
              'absolute inline-flex size-full animate-ping rounded-full opacity-60 [animation-duration:2.4s] motion-reduce:hidden',
              tone === 'down' ? 'bg-red-500' : 'bg-emerald-500',
            )}
          />
        )}
        <span
          className={cn(
            'relative inline-flex size-3 rounded-full',
            tone === 'down'
              ? 'bg-red-500'
              : tone === 'up'
                ? 'bg-emerald-500'
                : 'bg-muted-foreground/40',
          )}
        />
      </span>
      <div className="min-w-0">
        <p className="truncate text-[16px] font-semibold text-foreground">
          {headline}
        </p>
        <p className="truncate text-[12px] text-muted-foreground">
          {rows.length === 1
            ? t('1 endpoint')
            : t('{count} endpoints').replace('{count}', String(rows.length))}
          {paused > 0 && (
            <>
              <span className="mx-1.5">·</span>
              {t('{count} paused').replace('{count}', String(paused))}
            </>
          )}
          {lastChecked && (
            <>
              <span className="mx-1.5">·</span>
              {t('Last check')}: <DateTooltip date={lastChecked} live />
            </>
          )}
        </p>
      </div>
    </div>
  )
}

/** The downtime the target still allows over the period, and a bar of what is left. */
function BudgetPanel({
  target,
  allowed,
  remaining,
  spent,
  ready,
}: {
  target: number
  allowed: number
  remaining: number
  spent: number
  ready: boolean
}) {
  const t = useT()
  const { language } = useI18n()
  const left = Math.max(0, Math.min(1, 1 - spent))
  const over = remaining < 0
  return (
    <div className="rounded-lg border border-border bg-background/70 px-4 py-3.5 backdrop-blur-sm">
      <div className="flex items-baseline justify-between gap-3">
        <p className="text-[12px] text-muted-foreground">{t('Error budget')}</p>
        <p className="text-[11px] tabular-nums text-muted-foreground">
          {t('{target} target').replace('{target}', formatTarget(target))}
        </p>
      </div>
      <p
        className={cn(
          'mt-1 text-[20px] font-semibold tabular-nums',
          over ? 'text-red-600 dark:text-red-400' : 'text-foreground',
        )}
      >
        {!ready
          ? '-'
          : over
            ? t('{duration} over').replace(
                '{duration}',
                formatDowntime(-remaining, language),
              )
            : t('{duration} left').replace(
                '{duration}',
                formatDowntime(remaining, language),
              )}
      </p>
      <div className="mt-2.5 h-1.5 overflow-hidden rounded-full bg-muted">
        <div
          className={cn(
            'h-full rounded-full transition-[width] duration-500',
            left > 0.5
              ? 'bg-emerald-500'
              : left > 0
                ? 'bg-amber-500'
                : 'bg-red-500',
          )}
          style={{ width: ready ? `${left * 100}%` : '0%' }}
        />
      </div>
      <p className="mt-2 text-[11px] tabular-nums text-muted-foreground">
        {ready
          ? t('{used} of {allowed} allowed downtime used')
              .replace('{used}', formatDowntime(allowed - remaining, language))
              .replace('{allowed}', formatDowntime(allowed, language))
          : t('No checks ran in this period')}
      </p>
    </div>
  )
}

function statTiles(
  totals: ReturnType<typeof uptimeTotals>,
  t: ReturnType<typeof useT>,
  language: string,
): OverviewStatTile[] {
  return [
    { label: t('Incidents'), value: totals.incidents.toLocaleString(language) },
    { label: t('Downtime'), value: formatDowntime(totals.downtime, language) },
    {
      label: t('Mean time to recover'),
      value:
        totals.meanRecovery === null
          ? '-'
          : formatDowntime(totals.meanRecovery, language),
    },
    {
      label: t('Longest incident'),
      value:
        totals.longest > 0 ? formatDowntime(totals.longest, language) : '-',
    },
    {
      label: t('Last incident'),
      value: totals.ongoing ? (
        <span className="text-red-600 dark:text-red-400">{t('Ongoing')}</span>
      ) : totals.lastRecovery !== null ? (
        <DateTooltip
          date={new Date(totals.lastRecovery).toISOString()}
          live
          className="text-[20px] font-semibold text-foreground"
        />
      ) : (
        t('None')
      ),
    },
  ]
}

/**
 * Where an endpoint lives, as short as it reads: `api.acme.dev/v1/health`.
 * The usual parts drop out (GET, `https://`, an A record); a plain `http://`,
 * another method or another record stays, since it says something about the check.
 */
function endpointAddress(monitor: ParsedMonitor): string {
  if (monitor.type === 'dns') {
    const record = monitor.record || 'A'
    return record === 'A' ? monitor.domain : `${record} ${monitor.domain}`
  }
  if (monitor.type !== 'http') return probeTarget(monitor)
  const url = monitor.url.startsWith('https://')
    ? monitor.url.slice('https://'.length)
    : monitor.url
  const method = monitor.method || 'GET'
  return method === 'GET' ? url : `${method} ${url}`
}

/** One endpoint: what it checks, its bars over the period, its uptime and its last check. */
function EndpointRow({
  projectId,
  row,
  target,
  now,
  ready,
}: {
  projectId: string
  row: Row
  target: number
  now: number
  ready: boolean
}) {
  const t = useT()
  const { monitor, state, uptime, buckets } = row
  const Icon =
    MONITOR_TYPES.find((type) => type.value === monitor.type)?.icon ?? Globe
  const certificateDays =
    monitor.type === 'http' && monitor.certificateExpiresAt
      ? Math.floor((Date.parse(monitor.certificateExpiresAt) - now) / DAY)
      : null
  const below = uptime.uptime !== null && uptime.uptime < target

  const reading =
    state === 'paused'
      ? t('Paused')
      : state === 'pending'
        ? t('Waiting for the first check')
        : state === 'firing'
          ? monitor.result
            ? t(resultLabel(monitor.result))
            : t('Firing')
          : monitor.latency != null
            ? formatLatency(monitor.latency)
            : t('Responding')

  return (
    <li>
      <Link
        to="/projects/$projectId/monitors/$monitorId"
        params={{ projectId, monitorId: monitor.$id }}
        className={cn(
          'flex items-center gap-4 px-6 py-3.5 transition-colors hover:bg-accent/30',
          state === 'paused' && 'opacity-60',
        )}
      >
        <span className="relative flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-border bg-muted/50">
          <Icon aria-hidden className="h-4 w-4 text-muted-foreground" />
          <span
            aria-hidden
            className={cn(
              'absolute -end-0.5 -top-0.5 h-2.5 w-2.5 rounded-full border-2 border-card',
              state === 'firing'
                ? 'bg-red-500'
                : state === 'ok'
                  ? 'bg-emerald-500'
                  : 'bg-muted-foreground/40',
            )}
          />
        </span>
        <div className="min-w-0 flex-1 md:w-64 md:flex-none xl:w-80">
          <div className="flex min-w-0 items-center gap-2">
            <p className="truncate text-[13px] font-medium text-foreground">
              {monitor.name}
            </p>
            {certificateDays !== null &&
              certificateDays <= CERTIFICATE_WARNING_DAYS && (
                <Badge
                  variant={certificateDays < 0 ? 'error' : 'warning'}
                  className="h-5 shrink-0 px-1.5 text-[11px]"
                >
                  {certificateDays < 0
                    ? t('Certificate expired')
                    : t('Certificate expires in {count} days').replace(
                        '{count}',
                        String(certificateDays),
                      )}
                </Badge>
              )}
          </div>
          <p
            className="truncate text-xs text-muted-foreground"
            title={probeTarget(monitor)}
          >
            <span dir="ltr">{endpointAddress(monitor)}</span>
          </p>
        </div>
        <UptimeBars
          buckets={buckets}
          className="hidden h-8 min-w-0 flex-1 md:block"
          label={
            uptime.uptime === null
              ? monitor.name
              : `${monitor.name} ${formatUptime(uptime.uptime)}`
          }
        />
        <div className="w-36 shrink-0 text-end">
          <p
            className={cn(
              'text-[14px] font-semibold tabular-nums',
              below ? 'text-red-600 dark:text-red-400' : 'text-foreground',
            )}
          >
            {ready && uptime.uptime !== null
              ? formatUptime(uptime.uptime)
              : '-'}
          </p>
          <p
            title={reading}
            className={cn(
              'truncate text-[11px] tabular-nums',
              state === 'firing'
                ? 'text-red-600 dark:text-red-400'
                : 'text-muted-foreground',
            )}
          >
            {/* `310 ms` stays in that order inside Hebrew text. */}
            <bdi>{reading}</bdi>
          </p>
        </div>
      </Link>
    </li>
  )
}

function LoadError({ onRetry }: { onRetry: () => void }) {
  const t = useT()
  return (
    <div className="relative flex flex-col items-center gap-3 px-6 py-12 text-center">
      <AlertCircle className="h-8 w-8 text-muted-foreground" />
      <div className="max-w-sm">
        <p className="text-[13px] font-medium text-foreground">
          {t("Couldn't load uptime")}
        </p>
        <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
          {t(
            "We couldn't fetch the alert history. Check your connection and try again.",
          )}
        </p>
      </div>
      <Button variant="outline" size="sm" onClick={onRetry}>
        {t('Try again')}
      </Button>
    </div>
  )
}

/** No endpoint checks yet: what the tab shows once there is one, and the way to add it. */
function UptimeEmptyState({ onCreate }: { onCreate: () => void }) {
  const t = useT()
  return (
    <section className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex flex-col items-center px-6 py-14 text-center">
        <div
          aria-hidden
          className={cn(
            'mb-6 flex h-10 w-full max-w-md items-stretch gap-[3px]',
            FORCE_LTR_CLASS,
          )}
        >
          {Array.from({ length: 45 }, (_, index) => (
            <span
              key={index}
              className={cn(
                'flex-1 rounded-[2px]',
                index === 31
                  ? 'bg-amber-500/50'
                  : index === 32
                    ? 'bg-red-500/50'
                    : 'bg-emerald-500/40',
              )}
            />
          ))}
        </div>
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('See how reliable your endpoints are')}
        </h3>
        <p className="mt-2 max-w-md text-[13px] text-muted-foreground">
          {t(
            'Add an HTTP, DNS, TCP or SMTP check. Its uptime, incidents and error budget show up here as soon as it runs.',
          )}
        </p>
        <Button
          variant="brandCta"
          className="mt-6 h-9 px-4 text-[13px]"
          onClick={onCreate}
        >
          {t('Create endpoint check')}
        </Button>
      </div>
    </section>
  )
}

import { useState } from 'react'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import type { AnalyticsRelease } from '@/lib/react-query/hooks'
import {
  BREAKDOWN_COLLAPSED_ROWS,
  BreakdownHeader,
  BreakdownMessage,
  BreakdownSkeleton,
} from './BreakdownPanel'
import { ChangeBadge } from './ChangeBadge'
import { analyticsChangePercent } from './chart-series'
import { formatNumber, formatPercent, formatRatio } from './format'

type CompareMetric = {
  label: string
  value: (release: AnalyticsRelease) => number
  format: (value: number) => string
}

// Ratios as well as counts: a version released mid-range has had fewer days to
// gather users, so its counts trail the one before it by construction.
const COMPARE_METRICS: CompareMetric[] = [
  {
    label: 'Active users',
    value: (release) => release.visitors,
    format: formatNumber,
  },
  {
    label: 'Sessions',
    value: (release) => release.sessions,
    format: formatNumber,
  },
  { label: 'Events', value: (release) => release.events, format: formatNumber },
  {
    label: 'Sessions per user',
    value: (release) =>
      release.visitors > 0 ? release.sessions / release.visitors : 0,
    format: formatRatio,
  },
  {
    label: 'Events per session',
    value: (release) =>
      release.sessions > 0 ? release.events / release.sessions : 0,
    format: formatRatio,
  },
]

function formatFirstSeen(firstSeen: string | null | undefined): string {
  return firstSeen
    ? formatLocalizedDate(new Date(firstSeen), 'MMM d, yyyy')
    : '–'
}

type PreviousState = 'unknown' | 'none' | 'ambiguous' | 'absent' | 'found'

const PREVIOUS_MESSAGES: Partial<Record<PreviousState, string>> = {
  unknown: 'Order unknown: some versions have no first-seen date',
  none: 'No version was first seen before it in the retained data',
  ambiguous:
    'Unclear which version came before: several were first seen in the same second',
  // The breakdown is capped and ranked by visitors, so a missing row is not proof of no traffic.
  absent: 'No matching data in this range',
}

type ReleasesPanelProps = {
  /** Versions with traffic in the range, oldest first. */
  releases: readonly AnalyticsRelease[]
  /** Versions since the property was created, oldest first: real first-seen dates and release order. */
  history: readonly AnalyticsRelease[]
  /** Active users in the range across versions; undefined when a filter rules the total out. */
  activeUsers: number | undefined
  isLoading: boolean
  /** The version filter, which the comparison starts on. */
  filteredVersion: string | null
}

/**
 * App versions in the range, newest release first, and the selected version's
 * numbers against the release before it.
 */
export function ReleasesPanel({
  releases,
  history,
  activeUsers,
  isLoading,
  filteredVersion,
}: ReleasesPanelProps) {
  const t = useT()
  const [picked, setPicked] = useState<string | null>(null)
  const [pickedFor, setPickedFor] = useState(filteredVersion)
  // A new choice in the version menu replaces a row picked before it.
  if (pickedFor !== filteredVersion) {
    setPickedFor(filteredVersion)
    setPicked(null)
  }

  // Without first-seen dates (an API older than them) there is no release
  // order: rows keep the API's ranking and nothing has a previous release.
  const order = history
    .filter((release) => release.firstSeen)
    .map((release) => release.value)
  const firstSeen = new Map(
    history.map((release) => [release.value, release.firstSeen]),
  )
  const byVersion = new Map(releases.map((release) => [release.value, release]))
  const rows =
    order.length > 0
      ? [...releases].sort(
          (a, b) => order.indexOf(b.value) - order.indexOf(a.value),
        )
      : releases

  const selected =
    [picked, filteredVersion, rows[0]?.value].find(
      (version): version is string => !!version && byVersion.has(version),
    ) ?? null
  // The previous release is the group first seen latest, strictly before the
  // selected one; only a group of several is ambiguous. Any undated version
  // could fall anywhere, so one makes the whole order unknown.
  const selectedSeen = selected ? firstSeen.get(selected) : undefined
  const earlier = selectedSeen
    ? history.filter(
        (release) => release.firstSeen && release.firstSeen < selectedSeen,
      )
    : []
  const latestEarlier = earlier.reduce(
    (latest, release) =>
      (release.firstSeen ?? '') > latest ? (release.firstSeen ?? '') : latest,
    '',
  )
  const group = earlier.filter((release) => release.firstSeen === latestEarlier)
  const candidate = group.length === 1 ? group[0].value : null
  // History is bounded by retention and the 500 busiest versions, so "before
  // it" means first seen before it in the data we hold, not shipped before it.
  const previousState: PreviousState =
    !selectedSeen || history.some((release) => !release.firstSeen)
      ? 'unknown'
      : group.length === 0
        ? 'none'
        : candidate === null
          ? 'ambiguous'
          : byVersion.has(candidate)
            ? 'found'
            : 'absent'
  const previous =
    previousState === 'found' || previousState === 'absent' ? candidate : null
  const previousMessage = PREVIOUS_MESSAGES[previousState]
  const current = selected ? byVersion.get(selected) : undefined
  const before =
    previousState === 'found' && previous ? byVersion.get(previous) : undefined

  return (
    <div className="flex flex-col rounded-lg border border-border bg-card">
      <BreakdownHeader
        title="Releases"
        description="App versions in the order each was first seen in the retained data"
      />
      {rows.length === 0 ? (
        <div className="h-[240px] p-4">
          {isLoading ? (
            <BreakdownSkeleton rows={BREAKDOWN_COLLAPSED_ROWS - 2} />
          ) : (
            <BreakdownMessage>
              {t('No events with an appVersion prop in this range')}
            </BreakdownMessage>
          )}
        </div>
      ) : (
        <div className="grid lg:grid-cols-[3fr_2fr]">
          <div className="max-h-[320px] overflow-y-auto border-border p-2 lg:border-e">
            <table className="w-full text-[12px]">
              <thead>
                <tr className="text-start text-[11px] text-muted-foreground">
                  <th className="px-2 py-1.5 text-start font-medium">
                    {t('Version')}
                  </th>
                  <th className="px-2 py-1.5 text-end font-medium">
                    {t('Active users')}
                  </th>
                  <th className="px-2 py-1.5 text-end font-medium">
                    {t('Sessions')}
                  </th>
                  <th className="px-2 py-1.5 text-end font-medium">
                    {t('Share of active users')}
                  </th>
                  <th className="px-2 py-1.5 text-end font-medium">
                    {t('First seen')}
                  </th>
                </tr>
              </thead>
              <tbody>
                {rows.map((release) => (
                  <tr
                    key={release.value}
                    onClick={() => setPicked(release.value)}
                    aria-selected={release.value === selected}
                    className={cn(
                      'cursor-pointer rounded-md tabular-nums hover:bg-accent',
                      release.value === selected && 'bg-accent',
                    )}
                  >
                    <td className="px-2 py-1.5 font-mono text-foreground">
                      {release.value}
                    </td>
                    <td className="px-2 py-1.5 text-end">
                      {formatNumber(release.visitors)}
                    </td>
                    <td className="px-2 py-1.5 text-end">
                      {formatNumber(release.sessions)}
                    </td>
                    <td className="px-2 py-1.5 text-end text-muted-foreground">
                      {activeUsers
                        ? formatPercent(
                            Math.min(
                              100,
                              (release.visitors / activeUsers) * 100,
                            ),
                          )
                        : '–'}
                    </td>
                    <td className="px-2 py-1.5 text-end text-muted-foreground">
                      {formatFirstSeen(
                        firstSeen.get(release.value) ?? release.firstSeen,
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="p-4">
            <p className="text-[12px] font-medium text-foreground">
              {t('Compare with the version first seen before it')}
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              <span className="font-mono">{selected}</span>
              {previous ? (
                <>
                  {' '}
                  {t('vs')} <span className="font-mono">{previous}</span>
                </>
              ) : null}
              {previousMessage ? <> · {t(previousMessage)}</> : null}
            </p>
            <div className="mt-3 space-y-1.5">
              {current
                ? COMPARE_METRICS.map((metric) => {
                    const value = metric.value(current)
                    const previousValue = before
                      ? metric.value(before)
                      : undefined
                    return (
                      <div
                        key={metric.label}
                        className="flex items-center justify-between gap-4 text-[12px]"
                      >
                        <span className="text-muted-foreground">
                          {t(metric.label)}
                        </span>
                        <span className="flex items-center gap-2 tabular-nums">
                          <span className="font-medium text-foreground">
                            {metric.format(value)}
                          </span>
                          {previousValue !== undefined ? (
                            <span className="text-muted-foreground">
                              {metric.format(previousValue)}
                            </span>
                          ) : null}
                          <ChangeBadge
                            change={analyticsChangePercent(
                              value,
                              previousValue,
                            )}
                          />
                        </span>
                      </div>
                    )
                  })
                : null}
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

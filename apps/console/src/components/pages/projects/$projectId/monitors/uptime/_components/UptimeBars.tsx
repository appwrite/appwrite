import { useState } from 'react'
import {
  formatDowntime,
  formatUptime,
  type BucketState,
  type UptimeBucket,
} from '@/lib/alerts/uptime'
import { useI18n } from '@/lib/i18n'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import { cn } from '@/lib/utils'

const DAY = 86_400_000

/** The status colors the Monitors pages already use for OK, warning and firing. */
export const BUCKET_STYLES: Record<
  BucketState,
  { bar: string; dot: string; label: string }
> = {
  up: { bar: 'bg-emerald-500', dot: 'bg-emerald-500', label: 'Up' },
  degraded: {
    bar: 'bg-amber-500',
    dot: 'bg-amber-500',
    label: 'Degraded',
  },
  down: { bar: 'bg-red-500', dot: 'bg-red-500', label: 'Outage' },
  none: { bar: 'bg-muted', dot: 'bg-muted-foreground/30', label: 'No data' },
}

/** Delay between two bars of the first reveal, so the strip fills left to right. */
const REVEAL_STEP_MS = 6

/**
 * A period as a row of bars, one per stretch of time, colored by how much of
 * it the checks were down. Hovering a bar dims the others and says what
 * happened in it. Time runs left to right in every language.
 */
export function UptimeBars({
  buckets,
  label,
  showAffected = false,
  className,
}: {
  buckets: UptimeBucket[]
  /** What the strip says as a whole, for screen readers. */
  label: string
  /** Several checks are drawn together: say how many each bar caught. */
  showAffected?: boolean
  className?: string
}) {
  const [hovered, setHovered] = useState<number | null>(null)
  const bucket = hovered === null ? null : buckets[hovered]

  return (
    <div
      role="img"
      aria-label={label}
      className={cn('relative', FORCE_LTR_CLASS, className)}
      onMouseLeave={() => setHovered(null)}
    >
      <div className="flex h-full items-stretch gap-px sm:gap-[2px]">
        {buckets.map((entry, index) => (
          <div
            key={entry.start}
            onMouseEnter={() => setHovered(index)}
            className={cn(
              'min-w-px flex-1 rounded-[2px] transition-opacity duration-150',
              'animate-in fade-in-0 slide-in-from-bottom-1 motion-reduce:animate-none',
              BUCKET_STYLES[entry.state].bar,
              hovered !== null && hovered !== index && 'opacity-35',
            )}
            style={{
              animationDelay: `${index * REVEAL_STEP_MS}ms`,
              animationFillMode: 'both',
            }}
          />
        ))}
      </div>
      {bucket && hovered !== null && (
        <BucketCard
          bucket={bucket}
          position={(hovered + 0.5) / buckets.length}
          showAffected={showAffected}
        />
      )}
    </div>
  )
}

/** What one bar covers: its time, its uptime and how long it was down. */
function BucketCard({
  bucket,
  position,
  showAffected,
}: {
  bucket: UptimeBucket
  /** Where the bar sits along the strip, from 0 to 1. */
  position: number
  showAffected: boolean
}) {
  const t = useT()
  const { language } = useI18n()
  const style = BUCKET_STYLES[bucket.state]
  const uptime =
    bucket.observed > 0 ? 1 - bucket.downtime / bucket.observed : null
  // Keep the card inside the strip at either end.
  const shift = position < 0.15 ? '0%' : position > 0.85 ? '-100%' : '-50%'

  return (
    <div
      // The strip is kept left to right; the card reads in the page's own direction.
      dir={language === 'he' ? 'rtl' : 'ltr'}
      className="pointer-events-none absolute bottom-[calc(100%+8px)] z-20 min-w-[176px] rounded-md border border-border bg-popover px-3 py-2 text-[12px] shadow-md"
      style={{ left: `${position * 100}%`, transform: `translateX(${shift})` }}
    >
      <p className="mb-1.5 whitespace-nowrap text-[11px] text-muted-foreground">
        {bucketTitle(bucket)}
      </p>
      <div className="flex items-center justify-between gap-6">
        <span className="flex items-center gap-1.5 text-muted-foreground">
          <span
            aria-hidden
            className={cn('h-1.5 w-1.5 shrink-0 rounded-full', style.dot)}
          />
          {t(style.label)}
        </span>
        <span className="tabular-nums text-foreground">
          {uptime === null ? '-' : formatUptime(uptime)}
        </span>
      </div>
      {bucket.longestDown > 0 && (
        <div className="mt-1 flex justify-between gap-6 border-t border-border pt-1">
          <span className="text-muted-foreground">{t('Down for')}</span>
          <span className="tabular-nums text-foreground">
            {formatDowntime(bucket.longestDown, language)}
          </span>
        </div>
      )}
      {showAffected && bucket.affected > 1 && (
        <div className="flex justify-between gap-6">
          <span className="text-muted-foreground">
            {t('Endpoints affected')}
          </span>
          <span className="tabular-nums text-foreground">
            {bucket.affected}
          </span>
        </div>
      )}
    </div>
  )
}

/** `Nov 12`, `Nov 12 – Nov 13`, or `Nov 12, 08:00 – 16:00` for bars shorter than a day. */
function bucketTitle(bucket: UptimeBucket): string {
  const start = new Date(bucket.start)
  // The last bar ends where the period does, often at 23:59:59.999.
  const end = new Date(bucket.end - 1)
  if (bucket.end - bucket.start >= DAY - 1) {
    const first = formatLocalizedDate(start, 'MMM d')
    const last = formatLocalizedDate(end, 'MMM d')
    return first === last ? first : `${first} – ${last}`
  }
  return `${formatLocalizedDate(start, 'MMM d, HH:mm')} – ${formatLocalizedDate(new Date(bucket.end), 'HH:mm')}`
}

/** The bar colors, named. */
export function UptimeLegend({ className }: { className?: string }) {
  const t = useT()
  return (
    <ul className={cn('flex items-center gap-x-3 gap-y-1', className)}>
      {(['up', 'degraded', 'down', 'none'] as BucketState[]).map((state) => (
        <li key={state} className="flex items-center gap-1.5">
          <span
            aria-hidden
            className={cn('h-2 w-2 rounded-[2px]', BUCKET_STYLES[state].bar)}
          />
          {t(BUCKET_STYLES[state].label)}
        </li>
      ))}
    </ul>
  )
}

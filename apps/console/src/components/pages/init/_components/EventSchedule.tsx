import type { InitRevealSource } from '@/lib/init/dates'
import type { InitDisplayEvent, LaunchEventDayView } from '@/lib/init/types'
import { isLaunchEventDayLocked } from '@/lib/init/types'
import { scrollToInitDayCard } from '@/lib/init/scroll-to-day-card'
import { useInitPresenceActivity } from '@/lib/init/init-presence-context'
import { buildInitDayPreviewActivity } from '@/lib/init/init-presence-day-activity'
import { useT, type Translator } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { InitDayCountdown } from './InitDayCountdown'
import { Lock } from 'lucide-react'

const CARD_SHELL =
  'rounded-xl border border-border bg-card/50 overflow-hidden'

/**
 * "Day 3 · DECEMBER 2", or "Day 3 · DEC 2" when six cards share the row and
 * the full month would wrap beside the Live badge. A named day ("One more
 * thing") is its name alone.
 */
function scheduleDayHeading(
  day: LaunchEventDayView,
  compact: boolean,
  t: Translator,
): string {
  if (day.label) return t(day.label)
  if (!compact) return `${t(`Day ${day.day}`)} · ${t(day.dateLabel)}`
  const [month = '', date = ''] = day.dateLabel.split(' ')
  return `${t(`Day ${day.day}`)} · ${t(`${month.slice(0, 3)} ${date}`)}`
}

/** One column per day: five for a launch week, six with "One more thing". */
const WIDE_GRID_COLUMNS: Record<number, string> = {
  5: 'lg:grid-cols-5',
  6: 'md:grid-cols-3 lg:grid-cols-6',
}

interface EventScheduleProps {
  event: InitDisplayEvent
  fullWidth?: boolean
}

function LockedScheduleDayCard({
  day,
  event,
  currentDay,
  fullWidth = false,
  compact = false,
}: {
  day: Extract<LaunchEventDayView, { isLocked: true }>
  event: InitRevealSource
  currentDay: number
  fullWidth?: boolean
  compact?: boolean
}) {
  const t = useT()
  const { setTransientActivity } = useInitPresenceActivity()

  return (
    <button
      type="button"
      onClick={() => scrollToInitDayCard(day.day)}
      onMouseEnter={() => setTransientActivity(buildInitDayPreviewActivity(day, currentDay))}
      onMouseLeave={() => setTransientActivity(null)}
      onFocus={() => setTransientActivity(buildInitDayPreviewActivity(day, currentDay))}
      onBlur={() => setTransientActivity(null)}
      className={cn(
        'flex flex-col rounded-xl border border-dashed border-border bg-muted/20 p-4 text-start transition-colors',
        'cursor-pointer hover:bg-muted/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
        fullWidth ? 'min-w-0 w-full' : 'min-w-[200px] max-w-[220px] shrink-0',
      )}
    >
      <div className="flex items-start justify-between gap-2">
        <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
          {scheduleDayHeading(day, compact, t)}
        </p>
        <Lock className="size-3.5 shrink-0 text-muted-foreground" aria-hidden />
      </div>
      <p className="mt-3 text-[13px] font-medium text-muted-foreground">{t('Coming soon')}</p>
      <InitDayCountdown
        event={event}
        dayNumber={day.day}
        size="sm"
        className="mt-2"
      />
      {day.surprise ? null : (
        <p className="mt-2 text-[12px] leading-normal text-muted-foreground/80">
          {t('Unlocks on {date}').replace('{date}', t(day.dateLabel))}
        </p>
      )}
    </button>
  )
}

function ScheduleDayCard({
  day,
  currentDay,
  isRecapMode = false,
  fullWidth = false,
  compact = false,
}: {
  day: Exclude<LaunchEventDayView, { isLocked: true }>
  currentDay: number
  isRecapMode?: boolean
  fullWidth?: boolean
  compact?: boolean
}) {
  const t = useT()
  const { setTransientActivity } = useInitPresenceActivity()

  return (
    <button
      type="button"
      onClick={() => scrollToInitDayCard(day.day)}
      onMouseEnter={() => setTransientActivity(buildInitDayPreviewActivity(day, currentDay))}
      onMouseLeave={() => setTransientActivity(null)}
      onFocus={() => setTransientActivity(buildInitDayPreviewActivity(day, currentDay))}
      onBlur={() => setTransientActivity(null)}
      className={cn(
        'flex flex-col rounded-xl border bg-card/50 p-4 text-start transition-colors',
        'cursor-pointer hover:bg-accent/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
        fullWidth ? 'min-w-0 w-full' : 'min-w-[200px] max-w-[220px] shrink-0',
        !isRecapMode &&
          day.isLive &&
          'border-[color-mix(in_srgb,var(--brand-cta)_45%,var(--border))]',
        isRecapMode || !day.isLive
          ? 'border-border hover:border-border'
          : undefined,
      )}
    >
      <div className="flex items-start justify-between gap-2">
        <p className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
          {scheduleDayHeading(day, compact, t)}
        </p>
        {!isRecapMode && day.isLive ? (
          <Badge variant="error" className="text-[10px] shrink-0">
            {t('Live')}
          </Badge>
        ) : null}
      </div>

      {/* "Introducing" sits on its own line above the product name; every
          title reserves two lines so the descriptions line up. */}
      <h4 className="mt-3 min-h-[2lh] text-[15px] font-semibold leading-tight text-foreground">
        {day.title.startsWith('Introducing ') ? (
          <>
            <span className="block">{t('Introducing')}</span>
            <span className="block">
              {t(day.title.slice('Introducing '.length))}
            </span>
          </>
        ) : (
          t(day.title)
        )}
      </h4>
      <p className="mt-3 min-h-[2lh] line-clamp-2 text-[12px] leading-normal text-muted-foreground">
        {t(day.description)}
      </p>
    </button>
  )
}

function DayPickerCard({
  day,
  event,
  currentDay,
  isRecapMode = false,
  fullWidth = false,
  compact = false,
}: {
  day: LaunchEventDayView
  event: InitRevealSource
  currentDay: number
  isRecapMode?: boolean
  fullWidth?: boolean
  compact?: boolean
}) {
  if (isLaunchEventDayLocked(day)) {
    return (
      <LockedScheduleDayCard
        day={day}
        event={event}
        currentDay={currentDay}
        fullWidth={fullWidth}
        compact={compact}
      />
    )
  }

  return (
    <ScheduleDayCard
      day={day}
      currentDay={currentDay}
      isRecapMode={isRecapMode}
      fullWidth={fullWidth}
      compact={compact}
    />
  )
}

export function EventSchedule({ event, fullWidth = false }: EventScheduleProps) {
  const t = useT()
  if (event.days.length === 0) {
    return (
      <div className={CARD_SHELL}>
        <div className="px-6 py-8 text-center">
          <p className="text-[13px] text-muted-foreground">
            {t('The schedule will be announced closer to the event.')}
          </p>
        </div>
      </div>
    )
  }

  if (fullWidth) {
    return (
      <section>
        <div
          className={cn(
            'grid w-full grid-cols-1 gap-3 sm:grid-cols-2',
            WIDE_GRID_COLUMNS[event.days.length] ?? 'lg:grid-cols-5',
          )}
        >
          {event.days.map((day) => (
            <DayPickerCard
              key={day.day}
              day={day}
              event={event}
              currentDay={event.currentDay}
              isRecapMode={event.isRecapMode}
              fullWidth
              compact={event.days.length > 5}
            />
          ))}
        </div>
      </section>
    )
  }

  return (
    <section>
      <div className="-mx-1 overflow-x-auto px-1 pb-1">
        <div className="flex gap-3">
          {event.days.map((day) => (
            <DayPickerCard
              key={day.day}
              day={day}
              event={event}
              currentDay={event.currentDay}
              isRecapMode={event.isRecapMode}
            />
          ))}
        </div>
      </div>
    </section>
  )
}

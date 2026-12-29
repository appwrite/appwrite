import { useEffect, useMemo, useState } from 'react'
import type { InitDisplayEvent } from '@/lib/init/types'
import {
  formatLaunchEventDayName,
  isLaunchEventDayLocked,
} from '@/lib/init/types'
import { resolveInitCalendarDay } from '@/lib/init/dates'
import { useInitPresenceActivity } from '@/lib/init/init-presence-context'
import { buildInitCheckingScheduleActivity } from '@/lib/init/init-presence-activity'
import { formatInitScheduleDayDateLabel } from '@/lib/init/schedule-time'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { InitScheduleRow } from './InitScheduleRow'
import { ChevronLeft, ChevronRight } from 'lucide-react'
import { cn } from '@/lib/utils'

const CARD_SHELL = 'rounded-xl border border-border bg-card/50 overflow-hidden'

interface EventSchedulePanelProps {
  event: InitDisplayEvent
  /** When true, sticky positioning is handled by the parent column wrapper. */
  embedded?: boolean
}

function resolveDefaultScheduleDay(
  scheduleDays: number[],
  calendarDay: number,
): number {
  if (scheduleDays.length === 0) return 1

  if (calendarDay > 0 && scheduleDays.includes(calendarDay)) {
    return calendarDay
  }

  if (calendarDay > 0) {
    const pastOrToday = scheduleDays.filter((day) => day <= calendarDay)
    if (pastOrToday.length > 0) {
      return pastOrToday[pastOrToday.length - 1]!
    }
  }

  return scheduleDays[0]!
}

export function EventSchedulePanel({
  event,
  embedded = false,
}: EventSchedulePanelProps) {
  const t = useT()
  // Sessions can sit on a day with no launch-day card (e.g. the community recap).
  const scheduleDays = useMemo(() => {
    const days = new Set(event.days.map((day) => day.day))
    for (const item of event.schedule) {
      days.add(item.day)
    }
    return [...days].sort((a, b) => a - b)
  }, [event.days, event.schedule])

  // Follow the real calendar day, not the unlock / debug day slider.
  const calendarDay = useMemo(
    () => resolveInitCalendarDay(event.startDate),
    [event.startDate],
  )

  const defaultDay = resolveDefaultScheduleDay(scheduleDays, calendarDay)

  const [selectedDay, setSelectedDay] = useState(defaultDay)
  const { setTransientActivity } = useInitPresenceActivity()

  useEffect(() => {
    setSelectedDay(defaultDay)
  }, [defaultDay])

  const selectedDayInfo = event.days.find((day) => day.day === selectedDay)
  const dayEvents = event.schedule.filter((item) => item.day === selectedDay)
  const isCalendarToday = calendarDay > 0 && selectedDay === calendarDay

  const selectedIndex = scheduleDays.indexOf(selectedDay)
  const canGoPrevious = selectedIndex > 0
  const canGoNext =
    selectedIndex >= 0 && selectedIndex < scheduleDays.length - 1

  if (event.schedule.length === 0 || scheduleDays.length === 0) {
    return null
  }

  const amaCount = event.schedule.filter(
    (item) => item.platform === 'reddit',
  ).length
  // Init 4 streamed on YouTube; Init 5 holds its launches as Discord events.
  const sessionsLabel = event.schedule.some(
    (item) => item.platform === 'youtube',
  )
    ? amaCount === 1
      ? t('YouTube streams and a Reddit AMA')
      : t('YouTube streams and Reddit AMAs')
    : amaCount === 1
      ? t('Discord events and a Reddit AMA')
      : t('Discord events and Reddit AMAs')

  const selectedTitle =
    selectedDayInfo && !isLaunchEventDayLocked(selectedDayInfo)
      ? selectedDayInfo.title
      : null

  const selectedDateLabel =
    selectedDayInfo?.dateLabel ??
    (dayEvents.length > 0
      ? formatInitScheduleDayDateLabel(dayEvents[0]!.startsAt)
      : null)

  return (
    <div
      className={cn(
        CARD_SHELL,
        !embedded && 'lg:sticky lg:self-start lg:top-20',
      )}
      onMouseEnter={() =>
        setTransientActivity(buildInitCheckingScheduleActivity(selectedDay))
      }
      onMouseLeave={() => setTransientActivity(null)}
    >
      <div className="px-6 py-4">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <h3 className="text-[15px] font-semibold text-foreground">
              {event.isRecapMode ? t('Session replays') : t('Schedule')}
            </h3>
            <p className="mt-1 text-[13px] text-muted-foreground">
              {event.isRecapMode
                ? t('Session replays and community hangouts')
                : isCalendarToday
                  ? t("Today's sessions")
                  : sessionsLabel}
            </p>
          </div>
          {scheduleDays.length > 1 ? (
            <div className="flex shrink-0 items-center gap-0.5">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="size-7"
                disabled={!canGoPrevious}
                aria-label={t('Previous day')}
                onClick={() => {
                  if (!canGoPrevious) return
                  setSelectedDay(scheduleDays[selectedIndex - 1])
                }}
              >
                <ChevronLeft className="size-4" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="size-7"
                disabled={!canGoNext}
                aria-label={t('Next day')}
                onClick={() => {
                  if (!canGoNext) return
                  setSelectedDay(scheduleDays[selectedIndex + 1])
                }}
              >
                <ChevronRight className="size-4" />
              </Button>
            </div>
          ) : null}
        </div>
        <p className="mt-3 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
          {t(
            selectedDayInfo
              ? formatLaunchEventDayName(selectedDayInfo)
              : `Day ${selectedDay}`,
          )}
          {selectedDateLabel ? ` · ${t(selectedDateLabel)}` : null}
          {selectedTitle ? ` · ${t(selectedTitle)}` : null}
        </p>
      </div>
      <div className="border-t border-border" />
      {dayEvents.length > 0 ? (
        <ol className="divide-y divide-border">
          {dayEvents.map((item) => (
            <InitScheduleRow
              key={item.id}
              event={event}
              item={item}
              isRecapMode={event.isRecapMode}
            />
          ))}
        </ol>
      ) : (
        <div className="px-6 py-8 text-center">
          <p className="text-[13px] text-muted-foreground">
            {t('No sessions scheduled for this day.')}
          </p>
        </div>
      )}
    </div>
  )
}

import { useEffect, useState } from 'react'
import { Slider } from '@/components/ui/slider'
import { getMockInitActiveEvent } from '@/lib/init/active-event-debug'
import {
  formatInitMockCurrentDay,
  getInitEventDayCount,
  getInitMockCurrentDayMax,
  getInitMockDayAfter,
  getInitMockDayBannerExpired,
  INIT_MOCK_DAY_BEFORE,
} from '@/lib/init/mock-current-day'
import { formatLaunchEventDayName } from '@/lib/init/types'
import type { LaunchEvent } from '@/lib/init/types'
import {
  loadDebugOverrides,
  setDebugOverride,
  subscribeToDebugOverrides,
} from '@/lib/debug-overrides'

/** The slider's stops follow the simulated event: Init 5 adds "One more thing". */
function resolveMockDayStops(event: LaunchEvent | undefined) {
  const dayCount = getInitEventDayCount(event)
  return {
    dayCount,
    after: getInitMockDayAfter(dayCount),
    bannerExpired: getInitMockDayBannerExpired(dayCount),
    max: getInitMockCurrentDayMax(dayCount),
  }
}

function mockDayName(event: LaunchEvent | undefined, day: number): string {
  const entry = event?.days.find((candidate) => candidate.day === day)
  return entry ? formatLaunchEventDayName(entry) : `Day ${day}`
}

/** "days 1-3", or "days 1-5 and One more thing" for a named day. */
function unlockedDays(event: LaunchEvent | undefined, day: number): string {
  const entry = event?.days.find((candidate) => candidate.day === day)
  return entry?.label ? `days 1-${day - 1} and ${entry.label}` : `days 1-${day}`
}

export function DebugMenuInitDayPanel() {
  const [overrides, setOverrides] = useState(loadDebugOverrides)
  const event = getMockInitActiveEvent(overrides.mockInitActiveEventId)
  const stops = resolveMockDayStops(event)
  const selectedDay = Math.min(overrides.mockInitCurrentDay, stops.max)

  useEffect(() => subscribeToDebugOverrides(setOverrides), [])

  const sliderLabel =
    selectedDay === INIT_MOCK_DAY_BEFORE
      ? 'Before'
      : selectedDay === stops.after
        ? 'After'
        : selectedDay === stops.bannerExpired
          ? 'Banner off'
          : mockDayName(event, selectedDay)

  const previewCopy =
    selectedDay === INIT_MOCK_DAY_BEFORE
      ? 'Before the event - all days stay locked.'
      : selectedDay === stops.after
        ? 'Simulates after the event. Recap mode with all days unlocked.'
        : selectedDay === stops.bannerExpired
          ? 'Simulates 7+ days after the event. Org promo banner is hidden.'
          : `Simulates ${mockDayName(event, selectedDay)} - unlocks ${unlockedDays(event, selectedDay)} (schedule, detail cards, Discord sessions, live badges).`

  return (
    <div className="space-y-4 px-1 py-1" aria-label="Init current day">
      <div className="rounded-lg px-3 py-2.5">
        <p className="text-[13px] font-medium text-foreground">Current day</p>
        <p className="mt-0.5 text-[11px] text-[var(--network-globe-edge)]/80">
          {formatInitMockCurrentDay(selectedDay, event)}
        </p>
      </div>

      <div className="space-y-3 rounded-lg px-3 pb-3">
        <div className="flex items-center justify-between text-[11px] text-[var(--network-globe-edge)]/80">
          <span>Before</span>
          <span className="font-medium text-foreground">{sliderLabel}</span>
          <span>Banner off</span>
        </div>
        <Slider
          min={INIT_MOCK_DAY_BEFORE}
          max={stops.max}
          step={1}
          value={[selectedDay]}
          onValueChange={([value]) => {
            if (value !== undefined)
              setDebugOverride('mockInitCurrentDay', value)
          }}
          aria-label="Init current day"
        />
        <div className="flex justify-between text-[10px] text-[var(--network-globe-edge)]/60">
          <span>Day 1</span>
          <span>{mockDayName(event, stops.dayCount)}</span>
        </div>
        <p className="text-[11px] leading-relaxed text-[var(--network-globe-edge)]/80">
          {previewCopy}
        </p>
      </div>
    </div>
  )
}

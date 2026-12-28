'use client'

import * as React from 'react'
import { isSameDay, isSameYear } from 'date-fns'
import { Calendar as CalendarIcon, ChevronDown } from 'lucide-react'
import { DateRange } from 'react-day-picker'

import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import {
  findMatchingUsageDateRangePreset,
  getUsageDateRangePresetByValue,
  USAGE_DATE_RANGE_PRESET_GROUPS,
  type UsageDateRangePreset,
  type UsageDateRangePresetContext,
  type UsageDateRangePresetGroup,
} from '@/lib/usage/usage-date-range-presets'
import {
  finalizeDateRangeSelection,
  isFullCalendarDayRange,
  mergeCalendarRangeWithClocks,
  rememberDateRangeClocks,
  type DateRangeClocks,
} from '@/lib/usage/usage-date-range'
import { DateTimePickerTimeFields } from '@/components/global/shared/DateTimePickerTimeFields'
import type { HourMinute } from '@/lib/time-segments'
import {
  clampDateRangeToRetentionFloor,
  getLogRetentionCalendarMinDate,
  hasFiniteLogRetentionHours,
  isUsageDateRangePresetWithinRetention,
} from '@/lib/date-range-retention'
import { useT } from '@/lib/i18n/translate'
import { useLocalizedDateFormat } from '@/lib/i18n/use-localized-date-format'
import { useMediaMinWidth } from '@/hooks/use-media-min-width'
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'

export type DateRangePreset = UsageDateRangePreset

const WIDE_LAYOUT_MIN_WIDTH = 820

interface DateRangePickerProps {
  dateRange: DateRange | undefined
  onDateRangeChange: (range: DateRange | undefined) => void
  className?: string
  /** Radix PopoverContent `align` - default `end` for wide triggers in headers. */
  popoverContentAlign?: 'start' | 'center' | 'end'
  /**
   * Authoritative quick-select id when known (e.g. saved usage prefs).
   * Preferred over inferring from snapshotted `dateRange` timestamps.
   */
  presetId?: string | null
  /**
   * Plan log retention in hours. When finite, presets beyond retention and
   * calendar dates before the retention floor are disabled; selections are
   * clamped on apply.
   */
  retentionHours?: number | null
  /** Quick-select groups to show. Defaults to the Usage set. */
  presetGroups?: UsageDateRangePresetGroup[]
  /**
   * Anchor for open-ended presets ("All time"). Presets that need it are
   * hidden when it is missing.
   */
  presetContext?: UsageDateRangePresetContext
  /**
   * Start and end time of day. On for windows the API reads as exact
   * instants (usage, activity, analytics). Off for a date-only range.
   */
  showTime?: boolean
  /** Shown above the actions while `retentionHours` limits the range. */
  retentionNote?: React.ReactNode
}

export function DateRangePicker({
  dateRange,
  onDateRangeChange,
  className,
  popoverContentAlign = 'end',
  presetId = null,
  retentionHours = null,
  presetGroups = USAGE_DATE_RANGE_PRESET_GROUPS,
  presetContext,
  showTime = true,
  retentionNote,
}: DateRangePickerProps) {
  const t = useT()
  const since = presetContext?.since
  const PRESET_GROUPS = React.useMemo(
    () =>
      presetGroups
        .map((group) => ({
          ...group,
          presets: group.presets.filter(
            (preset) => !preset.requiresSince || !!since,
          ),
        }))
        .filter((group) => group.presets.length > 0),
    [presetGroups, since],
  )
  const findMatchingPreset = React.useCallback(
    (range: DateRange | undefined): UsageDateRangePreset | null =>
      findMatchingUsageDateRangePreset(range, { since }),
    [since],
  )
  const { formatDate } = useLocalizedDateFormat()
  const isWideLayout = useMediaMinWidth(WIDE_LAYOUT_MIN_WIDTH)
  const retentionLimited =
    retentionHours != null && hasFiniteLogRetentionHours(retentionHours)
  const calendarMinDate = React.useMemo(
    () =>
      retentionLimited
        ? getLogRetentionCalendarMinDate(retentionHours!)
        : undefined,
    [retentionLimited, retentionHours],
  )
  const calendarDisabled = React.useMemo(
    () => (calendarMinDate ? { before: calendarMinDate } : undefined),
    [calendarMinDate],
  )
  const isPresetEnabled = React.useCallback(
    (preset: UsageDateRangePreset) =>
      !retentionLimited ||
      isUsageDateRangePresetWithinRetention(preset, retentionHours!),
    [retentionHours, retentionLimited],
  )

  const emitDateRangeChange = React.useCallback(
    (range: DateRange | undefined) => {
      onDateRangeChange(range)
    },
    [onDateRangeChange],
  )

  const [isOpen, setIsOpen] = React.useState(false)
  const [pendingDateRange, setPendingDateRange] = React.useState<
    DateRange | undefined
  >(dateRange)
  const clocksRef = React.useRef<DateRangeClocks>(
    rememberDateRangeClocks({ start: null, end: null }, dateRange),
  )
  const pendingRef = React.useRef(pendingDateRange)
  pendingRef.current = pendingDateRange

  const assignPending = React.useCallback((range: DateRange | undefined) => {
    clocksRef.current = rememberDateRangeClocks(clocksRef.current, range)
    pendingRef.current = range
    setPendingDateRange(range)
    return range
  }, [])

  const commitPending = React.useCallback(
    (range: DateRange | undefined) => {
      const next =
        retentionLimited && range?.from && range.to
          ? (clampDateRangeToRetentionFloor(range, retentionHours!) ?? range)
          : range
      return assignPending(next)
    },
    [assignPending, retentionHours, retentionLimited],
  )

  React.useEffect(() => {
    if (!isOpen) {
      clocksRef.current = rememberDateRangeClocks(
        { start: null, end: null },
        dateRange,
      )
      pendingRef.current = dateRange
      setPendingDateRange(dateRange)
    }
  }, [dateRange, isOpen])

  const handlePendingDateRangeSelect = React.useCallback(
    (range: DateRange | undefined) => {
      if (showTime) {
        commitPending(mergeCalendarRangeWithClocks(range, clocksRef.current))
        return
      }
      if (!retentionLimited) {
        pendingRef.current = range
        setPendingDateRange(range)
        return
      }
      const next =
        clampDateRangeToRetentionFloor(range, retentionHours!) ?? range
      pendingRef.current = next
      setPendingDateRange(next)
    },
    [commitPending, retentionHours, retentionLimited, showTime],
  )

  const handleEdgeTime = React.useCallback(
    (edge: 'from' | 'to', next: HourMinute): HourMinute => {
      const current = pendingRef.current
      if (!current?.from) return next
      const base = edge === 'from' ? current.from : (current.to ?? current.from)
      const updated = new Date(base)
      updated.setHours(next.hour, next.minute, 0, 0)
      const range: DateRange =
        edge === 'from'
          ? { from: updated, to: current.to }
          : { from: current.from, to: updated }
      const committed = commitPending(range)
      const applied = edge === 'from' ? committed?.from : committed?.to
      if (!applied) return next
      return { hour: applied.getHours(), minute: applied.getMinutes() }
    },
    [commitPending],
  )

  const matchingPreset = React.useMemo(() => {
    if (presetId) {
      return (
        getUsageDateRangePresetByValue(presetId) ??
        findMatchingPreset(dateRange)
      )
    }
    return findMatchingPreset(dateRange)
  }, [dateRange, presetId, findMatchingPreset])

  const pendingMatchingPreset = React.useMemo(
    () => findMatchingPreset(pendingDateRange),
    [pendingDateRange, findMatchingPreset],
  )

  const [selectedPreset, setSelectedPreset] = React.useState<string | null>(
    null,
  )

  React.useEffect(() => {
    const matching = isOpen
      ? pendingMatchingPreset?.value
      : matchingPreset?.value
    setSelectedPreset(matching ?? null)
  }, [isOpen, matchingPreset?.value, pendingMatchingPreset?.value])

  const handleOpenChange = (open: boolean) => {
    if (open) {
      // Refresh rolling presets to a live window so quick-select stays matched.
      if (presetId) {
        const preset = getUsageDateRangePresetByValue(presetId)
        assignPending(preset ? preset.getRange({ since }) : dateRange)
      } else {
        assignPending(dateRange)
      }
      setIsOpen(true)
      return
    }

    if (isOpen) {
      assignPending(dateRange)
      setIsOpen(false)
    }
  }

  const handlePresetSelect = (preset: DateRangePreset) => {
    if (!isPresetEnabled(preset)) return
    const range = preset.getRange({ since })
    assignPending(range)
    setSelectedPreset(preset.value)
    emitDateRangeChange(range)
    setIsOpen(false)
  }

  const handlePresetValueChange = (value: string) => {
    const preset = getUsageDateRangePresetByValue(value)
    if (preset) {
      handlePresetSelect(preset)
    }
  }

  const handleClear = () => {
    assignPending(undefined)
    setSelectedPreset(null)
  }

  const handleApply = () => {
    emitDateRangeChange(
      finalizeDateRangeSelection(pendingRef.current, showTime),
    )
    setIsOpen(false)
  }

  const handleCancel = () => {
    assignPending(dateRange)
    setIsOpen(false)
  }

  const formatDateRange = (range: DateRange | undefined): string => {
    if (!range?.from) return t('Select date range')
    if (!range.to) {
      return formatDate(range.from, 'MMM d, yyyy')
    }
    if (isSameDay(range.from, range.to)) {
      if (isFullCalendarDayRange(range.from, range.to)) {
        return formatDate(range.from, 'MMM d, yyyy')
      }
      return `${formatDate(range.from, 'MMM d · h:mm a')} – ${formatDate(range.to, 'h:mm a')}`
    }
    if (isFullCalendarDayRange(range.from, range.to)) {
      return `${formatDate(range.from, 'MMM d')} - ${formatDate(range.to, 'MMM d, yyyy')}`
    }
    // Times don't fit the trigger on narrow screens; the calendar still shows
    // the exact range. Keep the year unless the whole range is this year.
    if (!isWideLayout) {
      const withinCurrentYear =
        isSameYear(range.from, new Date()) && isSameYear(range.from, range.to)
      return `${formatDate(range.from, 'MMM d')} - ${formatDate(range.to, withinCurrentYear ? 'MMM d' : 'MMM d, yyyy')}`
    }
    return `${formatDate(range.from, 'MMM d, h:mm a')} - ${formatDate(range.to, 'MMM d, h:mm a')}`
  }

  const triggerLabel = matchingPreset
    ? t(matchingPreset.label)
    : formatDateRange(dateRange)

  const pendingSummary = pendingMatchingPreset
    ? t(pendingMatchingPreset.label)
    : formatDateRange(pendingDateRange)

  const timeRow = showTime ? (
    <DateRangeTimeRow
      from={pendingDateRange?.from}
      to={pendingDateRange?.to}
      onStartTimeChange={(next) => handleEdgeTime('from', next)}
      onEndTimeChange={(next) => handleEdgeTime('to', next)}
      onConfirm={handleApply}
    />
  ) : null

  // `w-0 min-w-full` keeps the note from widening the auto-sized popover.
  const retentionRow =
    retentionLimited && retentionNote ? (
      <div className="w-0 min-w-full shrink-0 border-t border-border px-3.5 py-2.5 text-[12px] leading-relaxed text-muted-foreground">
        {retentionNote}
      </div>
    ) : null

  return (
    <Popover open={isOpen} onOpenChange={handleOpenChange}>
      <PopoverTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          className={cn(
            'h-8 gap-1.5 text-[12px] font-medium justify-start text-start min-w-[180px]',
            !dateRange && 'text-muted-foreground',
            className,
          )}
        >
          <CalendarIcon className="h-3.5 w-3.5 shrink-0" />
          <span className="flex-1 truncate text-start">{triggerLabel}</span>
          <ChevronDown className="h-3.5 w-3.5 opacity-50 shrink-0" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        className={cn(
          'flex max-h-(--radix-popover-content-available-height) flex-col overflow-hidden rounded-xl p-0 shadow-lg',
          isWideLayout
            ? 'w-auto max-w-[calc(100vw-1rem)]'
            : 'w-[min(calc(100vw-1rem),21.5rem)]',
        )}
        align={popoverContentAlign}
        sideOffset={4}
        collisionPadding={8}
      >
        {isWideLayout ? (
          <div className="flex min-h-0 flex-row items-stretch">
            <div className="flex w-[220px] shrink-0 flex-col border-e border-border bg-muted/25">
              <div className="shrink-0 border-b border-border/80 px-3 py-2.5">
                <p className="text-[11px] font-semibold leading-none text-foreground">
                  {t('Quick select')}
                </p>
              </div>
              <div className="flex min-h-0 flex-1 flex-col justify-start overflow-y-auto px-2 py-2">
                {PRESET_GROUPS.map((group, groupIndex) => (
                  <div
                    key={group.title ?? `group-${groupIndex}`}
                    className={cn(
                      groupIndex > 0 && 'mt-2 border-t border-border/60 pt-2',
                    )}
                  >
                    {group.title ? (
                      <p className="mb-1.5 px-2 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
                        {t(group.title)}
                      </p>
                    ) : null}
                    <div className="grid grid-cols-1 gap-0.5">
                      {group.presets.map((preset) => {
                        const isSelected = selectedPreset === preset.value
                        const presetEnabled = isPresetEnabled(preset)
                        return (
                          <button
                            key={preset.value}
                            type="button"
                            disabled={!presetEnabled}
                            onClick={() => handlePresetSelect(preset)}
                            className={cn(
                              'rounded-md px-2.5 py-1.5 text-start text-[12px] font-medium transition-colors',
                              'outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background',
                              presetEnabled
                                ? 'cursor-pointer'
                                : 'cursor-not-allowed opacity-50',
                              isSelected
                                ? 'bg-background text-foreground shadow-sm ring-1 ring-border'
                                : presetEnabled
                                  ? 'text-muted-foreground hover:bg-background/60 hover:text-foreground'
                                  : 'text-muted-foreground',
                            )}
                          >
                            {t(preset.label)}
                          </button>
                        )
                      })}
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div className="flex min-h-0 min-w-0 flex-1 flex-col bg-background">
              <div className="min-h-0 overflow-y-auto p-3">
                <Calendar
                  mode="range"
                  selected={pendingDateRange}
                  onSelect={handlePendingDateRangeSelect}
                  numberOfMonths={2}
                  disabled={calendarDisabled}
                  defaultMonth={
                    pendingDateRange?.from || dateRange?.from || new Date()
                  }
                />
              </div>
              {timeRow}
              {retentionRow}
              <div className="flex shrink-0 items-center justify-between gap-2 border-t border-border p-3">
                <Button
                  variant="ghost"
                  size="sm"
                  className="h-7 text-[11px]"
                  onClick={handleClear}
                >
                  {t('Clear')}
                </Button>
                <div className="flex items-center gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    className="h-7 text-[11px]"
                    onClick={handleCancel}
                  >
                    {t('Cancel')}
                  </Button>
                  <Button
                    size="sm"
                    className="h-7 text-[11px]"
                    onClick={handleApply}
                  >
                    {t('Apply')}
                  </Button>
                </div>
              </div>
            </div>
          </div>
        ) : (
          <div className="flex min-h-0 flex-col bg-background">
            <div className="border-b border-border px-3.5 py-3">
              <label
                htmlFor="date-range-quick-select"
                className="mb-1.5 block text-[10px] font-semibold uppercase tracking-wider text-muted-foreground"
              >
                {t('Quick select')}
              </label>
              <Select
                value={selectedPreset ?? undefined}
                onValueChange={handlePresetValueChange}
              >
                <SelectTrigger
                  id="date-range-quick-select"
                  size="sm"
                  className="h-9 w-full min-w-0 bg-muted/30 text-[13px]"
                >
                  <SelectValue placeholder={pendingSummary} />
                </SelectTrigger>
                <SelectContent
                  position="popper"
                  className="z-[10060]"
                  align="start"
                >
                  {PRESET_GROUPS.map((group, groupIndex) => (
                    <SelectGroup key={group.title ?? `group-${groupIndex}`}>
                      {group.title ? (
                        <SelectLabel className="text-[10px] font-semibold uppercase tracking-wider">
                          {t(group.title)}
                        </SelectLabel>
                      ) : null}
                      {group.presets.map((preset) => (
                        <SelectItem
                          key={preset.value}
                          value={preset.value}
                          disabled={!isPresetEnabled(preset)}
                          className="text-[13px]"
                        >
                          {t(preset.label)}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="min-h-0 overflow-y-auto px-2.5 pt-2 pb-1">
              <Calendar
                mode="range"
                selected={pendingDateRange}
                onSelect={handlePendingDateRangeSelect}
                numberOfMonths={1}
                disabled={calendarDisabled}
                defaultMonth={
                  pendingDateRange?.from || dateRange?.from || new Date()
                }
                className="mx-auto w-full p-0 [--cell-size:2.25rem]"
                classNames={{
                  root: 'w-full',
                  months: 'flex w-full flex-col relative',
                  month: 'flex w-full flex-col gap-2',
                  week: 'flex w-full mt-1',
                  weekdays: 'flex w-full',
                  caption_label: 'select-none font-medium text-[13px]',
                }}
              />
            </div>

            {timeRow}
            {retentionRow}

            <div className="flex shrink-0 items-center justify-between gap-2 border-t border-border bg-muted/20 px-3.5 py-2.5">
              <Button
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-[12px]"
                onClick={handleClear}
              >
                {t('Clear')}
              </Button>
              <div className="flex items-center gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  className="h-8 px-3 text-[12px]"
                  onClick={handleCancel}
                >
                  {t('Cancel')}
                </Button>
                <Button
                  size="sm"
                  className="h-8 px-3 text-[12px]"
                  onClick={handleApply}
                >
                  {t('Apply')}
                </Button>
              </div>
            </div>
          </div>
        )}
      </PopoverContent>
    </Popover>
  )
}

function DateRangeTimeField({
  label,
  hour,
  minute,
  disabled,
  onChange,
  onConfirm,
}: {
  label: string
  hour: number | null
  minute: number | null
  disabled?: boolean
  onChange: (next: HourMinute) => HourMinute
  onConfirm: () => void
}) {
  const labelId = React.useId()

  return (
    <div className="flex min-w-0 items-center justify-center gap-2">
      <span id={labelId} className="text-[13px] text-muted-foreground">
        {label}
      </span>
      <div
        className={cn(
          'inline-flex h-7 items-center rounded-md border border-border bg-transparent px-2',
          'focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50',
          disabled && 'opacity-40',
        )}
      >
        <DateTimePickerTimeFields
          hour={hour}
          minute={minute}
          disabled={disabled}
          onChange={onChange}
          onConfirm={onConfirm}
          aria-labelledby={labelId}
          unstyled
          className="gap-0"
          separatorClassName="px-0.5 text-muted-foreground/70"
        />
      </div>
    </div>
  )
}

function DateRangeTimeRow({
  from,
  to,
  onStartTimeChange,
  onEndTimeChange,
  onConfirm,
}: {
  from: Date | undefined
  to: Date | undefined
  onStartTimeChange: (next: HourMinute) => HourMinute
  onEndTimeChange: (next: HourMinute) => HourMinute
  onConfirm: () => void
}) {
  const t = useT()

  return (
    <div className="grid shrink-0 grid-cols-2 border-t border-border py-2">
      <DateRangeTimeField
        label={t('Start time')}
        hour={from ? from.getHours() : null}
        minute={from ? from.getMinutes() : null}
        disabled={!from}
        onChange={onStartTimeChange}
        onConfirm={onConfirm}
      />
      <DateRangeTimeField
        label={t('End time')}
        hour={to ? to.getHours() : null}
        minute={to ? to.getMinutes() : null}
        disabled={!from}
        onChange={onEndTimeChange}
        onConfirm={onConfirm}
      />
    </div>
  )
}

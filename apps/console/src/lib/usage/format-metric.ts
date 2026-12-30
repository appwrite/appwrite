import { getIntlLocale } from '@/lib/i18n/date-format'
import { formatDollars, localizeDigits } from '@/lib/i18n/currency'

const BYTE_BASE = 1000
const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB'] as const

type ByteUnit = (typeof BYTE_UNITS)[number]

function getByteUnitIndex(bytes: number): number {
  if (bytes <= 0) return 0
  return Math.min(
    Math.floor(Math.log(bytes) / Math.log(BYTE_BASE)),
    BYTE_UNITS.length - 1,
  )
}

function trimTrailingZeros(value: string): string {
  return value.replace(/(\.\d*?)0+$/, '$1').replace(/\.$/, '')
}

/** Decimal places by unit - smaller units keep a fractional digit for readability. */
function getByteDecimals(scaled: number, unit: ByteUnit): number {
  if (unit === 'B') return 0
  if (unit === 'KB' || unit === 'MB') return 1
  if (scaled >= 100) return 0
  if (scaled >= 10) return 1
  return 2
}

export interface FormatCompactBytesOptions {
  /** When false, omits the space between value and unit (e.g. `12.5MB`). Default false. */
  compact?: boolean
}

/**
 * Compact byte formatter for overview KPIs, lists, and charts.
 * KB/MB always show at least one decimal when the scaled value is fractional;
 * whole MB/KB values show a single decimal (e.g. `12.0MB`).
 */
export function formatCompactBytes(
  bytes: number,
  options: FormatCompactBytesOptions = {},
): string {
  const { compact = true } = options
  const separator = compact ? '' : ' '

  if (!Number.isFinite(bytes) || bytes <= 0) {
    return compact ? '0B' : '0 B'
  }

  const unitIndex = getByteUnitIndex(bytes)
  const unit = BYTE_UNITS[unitIndex]
  const scaled = bytes / BYTE_BASE ** unitIndex
  const decimals = getByteDecimals(scaled, unit)

  let amount: string
  if (unit === 'KB' || unit === 'MB') {
    amount = scaled.toFixed(1)
  } else {
    amount = trimTrailingZeros(scaled.toFixed(decimals))
  }

  return localizeDigits(`${amount}${separator}${unit}`)
}

const BYTE_AXIS_SHORT_UNITS: Record<ByteUnit, string> = {
  B: 'B',
  KB: 'KB',
  MB: 'MB',
  GB: 'GB',
  TB: 'TB',
}

/**
 * Y-axis tick formatter that keeps every tick in the same unit (based on chart max)
 * so labels stay ordered and readable, e.g. `0MB`, `500KB`, `1.2MB`, `2.4MB`.
 */
export function createCompactBytesAxisTickFormatter(referenceBytes: number) {
  const unitIndex =
    !Number.isFinite(referenceBytes) || referenceBytes <= 0
      ? 2
      : getByteUnitIndex(referenceBytes)
  const shortUnit = BYTE_AXIS_SHORT_UNITS[BYTE_UNITS[unitIndex]]
  const divisor = BYTE_BASE ** unitIndex

  return (bytes: number): string => {
    if (!Number.isFinite(bytes) || bytes <= 0) {
      return `0${shortUnit}`
    }

    const scaled = bytes / divisor

    if (unitIndex === 0) {
      return `${Math.round(scaled)}${shortUnit}`
    }

    if (scaled >= 100) {
      return `${Math.round(scaled)}${shortUnit}`
    }

    return localizeDigits(`${trimTrailingZeros(scaled.toFixed(1))}${shortUnit}`)
  }
}

/** Short Y-axis labels: `12.5MB`, `1.2GB`, `800KB`. */
export function formatCompactBytesAxis(bytes: number): string {
  const label = formatCompactBytes(bytes, { compact: true })
  return label.replace(/(\d)[.,]0(?=[KMGTP]B$)/, '$1')
}

export interface FormatCompactCountOptions {
  compact?: boolean
  /**
   * Most decimals kept below 100 of a unit; trailing zeros are dropped. Default 1.
   * Plan quotas pass 2 so 1,750,000 reads read `1.75M`, not `1.8M`.
   */
  decimals?: number
}

/** Compact count formatter for requests and similar metrics (`1.2M`, `12.5K`). */
export function formatCompactCount(
  num: number,
  options: FormatCompactCountOptions = {},
): string {
  const { compact = true, decimals = 1 } = options

  if (!Number.isFinite(num) || num <= 0) {
    return '0'
  }

  if (num >= 1_000_000_000) {
    const scaled = num / 1_000_000_000
    const amount =
      scaled >= 100
        ? Math.round(scaled).toString()
        : localizeDigits(trimTrailingZeros(scaled.toFixed(decimals)))
    return compact ? `${amount}B` : `${amount} B`
  }

  if (num >= 1_000_000) {
    const scaled = num / 1_000_000
    const amount =
      scaled >= 100
        ? Math.round(scaled).toString()
        : localizeDigits(trimTrailingZeros(scaled.toFixed(decimals)))
    return compact ? `${amount}M` : `${amount} M`
  }

  if (num >= 10_000) {
    const scaled = num / 1_000
    const amount =
      scaled >= 100
        ? Math.round(scaled).toString()
        : localizeDigits(trimTrailingZeros(scaled.toFixed(decimals)))
    return compact ? `${amount}K` : `${amount} K`
  }

  if (num >= 1_000) {
    return compact
      ? localizeDigits(`${trimTrailingZeros((num / 1_000).toFixed(decimals))}K`)
      : localizeDigits(`${trimTrailingZeros((num / 1_000).toFixed(decimals))} K`)
  }

  return Math.round(num).toLocaleString(getIntlLocale())
}

/** Axis-friendly count labels. */
export function formatCompactCountAxis(num: number): string {
  return formatCompactCount(num, { compact: true })
}

type CountAxisUnit = 'plain' | 'K' | 'M' | 'B'

function getCountAxisUnit(max: number): CountAxisUnit {
  if (!Number.isFinite(max) || max <= 0) return 'plain'
  if (max >= 1_000_000_000) return 'B'
  if (max >= 1_000_000) return 'M'
  if (max >= 1_000) return 'K'
  return 'plain'
}

/**
 * Y-axis tick formatter that keeps every tick in the same unit (based on chart max).
 */
export function createCompactCountAxisTickFormatter(referenceCount: number) {
  const unit = getCountAxisUnit(referenceCount)
  const divisor =
    unit === 'B'
      ? 1_000_000_000
      : unit === 'M'
        ? 1_000_000
        : unit === 'K'
          ? 1_000
          : 1
  const suffix = unit === 'plain' ? '' : unit

  return (num: number): string => {
    if (!Number.isFinite(num) || num <= 0) {
      return unit === 'plain' ? '0' : `0${suffix}`
    }

    if (unit === 'plain') {
      return Math.round(num).toLocaleString(getIntlLocale())
    }

    const scaled = num / divisor

    if (scaled >= 100) {
      return `${Math.round(scaled)}${suffix}`
    }

    return localizeDigits(`${trimTrailingZeros(scaled.toFixed(1))}${suffix}`)
  }
}

/** Short Y-axis labels for GB-hours. */
export function createGbHoursAxisTickFormatter(referenceGbHours: number) {
  const useK = Number.isFinite(referenceGbHours) && referenceGbHours >= 1_000

  return (gbHours: number): string => {
    if (!Number.isFinite(gbHours) || gbHours <= 0) {
      return '0'
    }

    if (useK) {
      const scaled = gbHours / 1_000
      if (scaled >= 100) {
        return `${Math.round(scaled)}k`
      }
      return trimGbHoursValue(scaled) + 'k'
    }

    return trimGbHoursValue(gbHours)
  }
}

/**
 * An amount in US dollars that can be far below a cent, as one AI request
 * costs: two decimals from $1, and below it as many as three digits need, so a
 * small amount never reads as nothing: `$1,234.50`, `$0.0123`, `$0.000412`.
 */
export function formatUsd(usd: number): string {
  if (!Number.isFinite(usd) || usd <= 0) return formatDollars(0)
  if (usd >= 0.995) {
    return formatDollars(
      usd.toLocaleString('en-US', {
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
      }),
    )
  }
  // A billionth is the least the API counts.
  if (usd < 1e-9) return `<${formatDollars('0.000000001')}`
  const decimals = Math.min(9, 2 - Math.floor(Math.log10(usd)))
  const amount = trimTrailingZeros(usd.toFixed(decimals))
  // Cents are written whole: `$0.50`, never `$0.5`.
  return formatDollars(/\.\d$/.test(amount) ? `${amount}0` : amount)
}

/**
 * Y-axis ticks in dollars, with the same decimals on each. The chart breaks a
 * label at a space, so the one in `US$ 16` does not break.
 */
export function createUsdAxisTickFormatter(referenceUsd: number) {
  const dollars = (amount: number | string) =>
    formatDollars(amount).replace(' ', '\u00a0')
  if (referenceUsd >= 1_000) {
    const format = createCompactCountAxisTickFormatter(referenceUsd)
    // The count is already in the reader's digits: add only the symbol.
    const symbol = dollars('')
    return (usd: number): string =>
      usd > 0 ? `${symbol}${format(usd)}` : dollars(0)
  }
  const decimals =
    !(referenceUsd > 0) || referenceUsd >= 10
      ? 0
      : Math.min(9, Math.max(2, 1 - Math.floor(Math.log10(referenceUsd))))
  return (usd: number): string =>
    dollars(usd > 0 ? usd.toFixed(decimals) : 0)
}

export type UsageChartAxisFormat = 'count' | 'bytes' | 'gbhours' | 'usd'

export function createUsageChartAxisTickFormatter(
  format: UsageChartAxisFormat,
  referenceMax: number,
) {
  switch (format) {
    case 'bytes':
      return createCompactBytesAxisTickFormatter(referenceMax)
    case 'gbhours':
      return createGbHoursAxisTickFormatter(referenceMax)
    case 'usd':
      return createUsdAxisTickFormatter(referenceMax)
    case 'count':
    default:
      return createCompactCountAxisTickFormatter(referenceMax)
  }
}

export function getChartSeriesMax(
  points: readonly { total?: number; value?: number }[],
): number {
  return points.reduce((max, point) => {
    const value = point.total ?? point.value ?? 0
    return Math.max(max, value)
  }, 0)
}

/** MB-seconds to GB-hours (same divisor as cloud billing aggregation). */
export const MB_SECONDS_PER_GB_HOUR = 1000 * 3600

export function mbSecondsToGbHours(mbSeconds: number): number {
  if (!Number.isFinite(mbSeconds) || mbSeconds <= 0) return 0
  return mbSeconds / MB_SECONDS_PER_GB_HOUR
}

function trimGbHoursValue(gbHours: number): string {
  if (gbHours >= 100) return Math.round(gbHours).toLocaleString(getIntlLocale())
  if (gbHours >= 10) {
    return localizeDigits(gbHours.toFixed(1).replace(/\.0$/, ''))
  }
  if (gbHours >= 1) return localizeDigits(gbHours.toFixed(1))
  if (gbHours >= 0.01) return localizeDigits(gbHours.toFixed(2))
  return localizeDigits(
    gbHours.toFixed(3).replace(/0+$/, '').replace(/\.$/, ''),
  )
}

export const GB_HOURS_UNIT_SHORT = 'GBH'

export const GB_HOURS_UNIT_TOOLTIP =
  'GB hours (GBH). Compute time based on memory allocated to functions and sites multiplied by execution duration.'

function formatGbHoursCore(gbHours: number): string {
  if (!Number.isFinite(gbHours) || gbHours <= 0) return '0'
  if (gbHours >= 1_000) {
    return `${trimGbHoursValue(gbHours / 1_000)}k`
  }
  return trimGbHoursValue(gbHours)
}

/** Compact GB-hours formatter for overview KPIs, lists, and charts. */
export function formatGbHoursTotal(gbHours: number): string {
  return `${formatGbHoursCore(gbHours)}${GB_HOURS_UNIT_SHORT}`
}

export function formatGbHoursValue(gbHours: number): string {
  return formatGbHoursTotal(gbHours)
}

/** Short Y-axis labels for GB-hours. */
export function formatGbHoursAxisValue(gbHours: number): string {
  return formatGbHoursCore(gbHours)
}

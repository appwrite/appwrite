export const USAGE_HISTORY_LIMIT_EXCEEDED_TYPE = 'limit_history_exceeded'
export const USAGE_ADDON_NOT_FOUND_TYPE = 'addon_not_found'
export const USAGE_RATE_LIMIT_EXCEEDED_TYPE = 'general_rate_limit_exceeded'
/** Console-side: a gauge chart would need more reads than it may send. */
export const USAGE_GAUGE_RANGE_TOO_LARGE_TYPE = 'usage_gauge_range_too_large'
/** Console-side: one interval bucket holds more rows than one read returns. */
export const USAGE_GAUGE_BUCKET_TOO_LARGE_TYPE = 'usage_gauge_bucket_too_large'

function getErrorCandidate(error: unknown): {
  code?: number
  status?: number
  type?: string
  message?: string
} | null {
  if (!error || typeof error !== 'object') return null
  return error as {
    code?: number
    status?: number
    type?: string
    message?: string
  }
}

export function isUsageHistoryLimitExceededError(error: unknown): boolean {
  // Addon errors can also be 402; keep them out of retention-limit handling.
  if (isUsageAddonNotFoundError(error)) return false

  const candidate = getErrorCandidate(error)
  if (!candidate) return false

  const code = candidate.code ?? candidate.status
  if (code === 402) return true
  if (candidate.type === USAGE_HISTORY_LIMIT_EXCEEDED_TYPE) return true

  const message =
    typeof candidate.message === 'string' ? candidate.message.toLowerCase() : ''
  return (
    message.includes('log retention') ||
    message.includes('limit_history_exceeded') ||
    message.includes('history has been exceeded')
  )
}

export function isUsageAddonNotFoundError(error: unknown): boolean {
  const candidate = getErrorCandidate(error)
  if (!candidate) return false

  if (candidate.type === USAGE_ADDON_NOT_FOUND_TYPE) return true

  const message =
    typeof candidate.message === 'string' ? candidate.message.toLowerCase() : ''
  return (
    message.includes('addon_not_found') || message.includes('addon not found')
  )
}

export function isUsageRateLimitError(error: unknown): boolean {
  const candidate = getErrorCandidate(error)
  if (!candidate) return false

  return (
    (candidate.code ?? candidate.status) === 429 ||
    candidate.type === USAGE_RATE_LIMIT_EXCEEDED_TYPE
  )
}

function hasErrorType(error: unknown, type: string): boolean {
  return getErrorCandidate(error)?.type === type
}

export type UsageChartErrorCopy = {
  title: string
  message: string
  isRetentionLimit: boolean
  isAddonNotFound: boolean
  /** Retrying sends the same reads again, so only a new range or interval helps. */
  isTooLarge?: boolean
  retentionDays?: number
}

export function shouldSuppressUsageChartRetry(
  copy: Pick<
    UsageChartErrorCopy,
    'isRetentionLimit' | 'isAddonNotFound' | 'isTooLarge'
  >,
): boolean {
  return (
    copy.isRetentionLimit || copy.isAddonNotFound || Boolean(copy.isTooLarge)
  )
}

export function resolveUsageChartErrorCopy(
  error: unknown,
  retentionDays: number,
  fallback: { title: string; message: string },
): UsageChartErrorCopy {
  if (isUsageAddonNotFoundError(error)) {
    return {
      title: 'Premium Geo DB required',
      message:
        'Enable the Premium Geo DB addon for this project to view city and country usage breakdowns.',
      isRetentionLimit: false,
      isAddonNotFound: true,
    }
  }

  if (hasErrorType(error, USAGE_GAUGE_RANGE_TOO_LARGE_TYPE)) {
    return {
      title: 'Too much data for this interval',
      message: 'Choose a coarser interval or a shorter date range.',
      isRetentionLimit: false,
      isAddonNotFound: false,
      isTooLarge: true,
    }
  }

  if (hasErrorType(error, USAGE_GAUGE_BUCKET_TOO_LARGE_TYPE)) {
    return {
      title: 'Too many resources to chart',
      message:
        'This chart sums more resources per interval than one usage read returns.',
      isRetentionLimit: false,
      isAddonNotFound: false,
      isTooLarge: true,
    }
  }

  // Before the retention check, which also matches on message text.
  if (isUsageRateLimitError(error)) {
    return {
      title: 'Too many usage requests',
      message:
        'Usage reads for this project are rate limited. Try again in a minute.',
      isRetentionLimit: false,
      isAddonNotFound: false,
    }
  }

  if (!isUsageHistoryLimitExceededError(error)) {
    return {
      title: fallback.title,
      message: fallback.message,
      isRetentionLimit: false,
      isAddonNotFound: false,
    }
  }

  return {
    title: 'Date range exceeds log retention',
    message: fallback.message,
    retentionDays,
    isRetentionLimit: true,
    isAddonNotFound: false,
  }
}

import { isStaleChunkLoadError } from '@/lib/stale-chunk-error'
import { isIndexedDBMutationError } from '@/lib/upload-queue/indexeddb'
import { isWebGLContextError } from '@/lib/webgl'
import {
  isUsageAddonNotFoundError,
  isUsageHistoryLimitExceededError,
} from '@/lib/usage/usage-history-errors'

function getErrorCode(error: unknown): number | undefined {
  if (!error || typeof error !== 'object') return undefined
  const withCode = error as { code?: number; status?: number }
  return withCode.code ?? withCode.status
}

/** Link scanners (Outlook SafeLinks and similar) reject with this string while crawling public pages. */
function isLinkScannerError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : error
  return (
    typeof message === 'string' &&
    message.startsWith('Object Not Found Matching Id:')
  )
}

/**
 * Automated browsers that blank out `Blob` crash react-hook-form's `instanceof Blob`
 * check on sign-in. Every real browser has `Blob`, so customers never match.
 */
function isMissingBlobError(error: unknown): boolean {
  return (
    error instanceof TypeError &&
    error.message === "Right-hand side of 'instanceof' is not an object" &&
    typeof globalThis.Blob !== 'function'
  )
}

/** Errors we intentionally do not send to Sentry (auth redirects, deploy churn, etc.). */
export function shouldSkipSentryError(error: unknown): boolean {
  if (getErrorCode(error) === 401) return true
  if (isLinkScannerError(error)) return true
  if (isMissingBlobError(error)) return true
  if (isStaleChunkLoadError(error)) return true
  if (isIndexedDBMutationError(error)) return true
  if (isWebGLContextError(error)) return true
  if (isUsageHistoryLimitExceededError(error)) return true
  if (isUsageAddonNotFoundError(error)) return true
  return false
}

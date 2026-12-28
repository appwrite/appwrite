import {
  captureException,
  captureMessage,
  flush,
  getClient,
  init,
  lastEventId,
  setContext,
  setTag,
  setUser,
} from '@sentry/tanstackstart-react'
import { getRuntimeConfig } from '@/lib/runtime-config'
import {
  getSentryEnvironment,
  isLocalDevelopmentRuntime,
} from '@/lib/sentry/environment'
import {
  redactSentryBreadcrumb,
  redactSentryEvent,
} from '@/lib/sentry/redact-url'
import { shouldSkipSentryError } from '@/lib/sentry/skip-error'

const SentryClientApi = {
  captureException,
  captureMessage,
  flush,
  getClient,
  init,
  lastEventId,
  setContext,
  setTag,
  setUser,
} as const

let sentryInitialized = false

type InitSentryClientOptions = {
  /** Debug menu test only: allow init on localhost / Vite dev. */
  force?: boolean
}

/**
 * Initialize the browser Sentry client when a DSN is configured.
 * Idempotent: safe to call multiple times (e.g. after consent, HMR, debug test).
 */
export function initSentryClient(options?: InitSentryClientOptions): boolean {
  if (typeof window === 'undefined') return false
  if (sentryInitialized) return !!getClient()

  const sentryDsn = getRuntimeConfig().sentryDsn
  if (!sentryDsn) return false
  if (!options?.force && isLocalDevelopmentRuntime()) return false

  init({
    dsn: sentryDsn,
    environment: getSentryEnvironment(),
    sendDefaultPii: false,
    beforeSend(event, hint) {
      if (shouldSkipSentryError(hint.originalException)) return null
      return redactSentryEvent(event)
    },
    beforeBreadcrumb: redactSentryBreadcrumb,
  })
  sentryInitialized = true
  return !!getClient()
}

export function isSentryClientInitialized(): boolean {
  return sentryInitialized && !!getClient()
}

/**
 * Run `fn` against the Sentry SDK after init. Callers should dynamic-import
 * this module so the SDK stays out of the public first-load graph (INP).
 */
export function withSentryClient(
  fn: (sentry: typeof SentryClientApi) => void,
  options?: InitSentryClientOptions,
): boolean {
  if (!initSentryClient(options)) return false
  fn(SentryClientApi)
  return true
}

export type SentryDebugTestResult =
  | { ok: true; eventId: string }
  | { ok: false; reason: string; eventId?: string }

/**
 * Force-init Sentry and send a test exception (bypasses cookie-consent gating).
 * Awaits flush so a network request should appear before this resolves.
 */
export async function sendSentryDebugTestError(): Promise<SentryDebugTestResult> {
  if (typeof window === 'undefined') {
    return { ok: false, reason: 'Not in a browser context' }
  }

  const sentryDsn = getRuntimeConfig().sentryDsn
  if (!sentryDsn) {
    return { ok: false, reason: 'VITE_SENTRY_DSN is not set in runtime config' }
  }

  if (!initSentryClient({ force: true })) {
    return { ok: false, reason: 'Sentry client failed to initialize' }
  }

  const eventId = captureException(new Error('Debug menu Sentry test error'), {
    tags: { error_source: 'debug-menu' },
    extra: {
      timestamp: new Date().toISOString(),
      environment: getSentryEnvironment(),
    },
  })

  const resolvedId = eventId || lastEventId()
  if (!resolvedId) {
    return {
      ok: false,
      reason: 'captureException did not produce an event id',
    }
  }

  const flushed = await flush(5000)
  if (!flushed) {
    return {
      ok: false,
      eventId: resolvedId,
      reason:
        'Flush timed out. Check Network for ingest.us.sentry.io (ad blockers often block it).',
    }
  }

  return { ok: true, eventId: resolvedId }
}

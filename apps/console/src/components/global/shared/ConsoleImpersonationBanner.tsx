import { Share, UserRound } from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import { useEffect, useState } from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  HeaderAlertBar,
  headerAlertGhostButtonClass,
  headerAlertOutlineButtonClass,
} from '@/components/global/shared/HeaderAlertBar'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  buildConsoleImpersonationShareUrl,
  CONSOLE_IMPERSONATION_CHANGED_EVENT,
  hasConsoleImpersonationSessionTarget,
  isConsoleImpersonationActive,
  readConsoleImpersonationOperatorSnapshot,
} from '@/lib/console-impersonation'
import { useT } from '@/lib/i18n/translate'
import { copyToClipboard } from '@/lib/utils/context-menu'

/** No `account.get` - session target + operator snapshot only (e.g. account-access-blocked). */
function ConsoleImpersonationBannerSession({ className }: { className?: string }) {
  const t = useT()
  const [, bump] = useState(0)
  useEffect(() => {
    const onChange = () => bump((n) => n + 1)
    window.addEventListener(CONSOLE_IMPERSONATION_CHANGED_EVENT, onChange)
    return () =>
      window.removeEventListener(CONSOLE_IMPERSONATION_CHANGED_EVENT, onChange)
  }, [])

  if (!hasConsoleImpersonationSessionTarget()) return null

  const operatorSnapshot = readConsoleImpersonationOperatorSnapshot()
  const operatorLabel =
    operatorSnapshot?.name?.trim() ||
    operatorSnapshot?.email?.trim() ||
    t('Operator')
  const summary = t(
    'Impersonation active. Operating as another console user. Exit to return to your operator session.',
  )

  return (
    <HeaderAlertBar
      variant="warning"
      icon={UserRound}
      role="status"
      aria-label={summary}
      className={className}
      action={
        <button
          type="button"
          className={headerAlertOutlineButtonClass('warning')}
          aria-label={t('Exit impersonation')}
          onClick={() =>
            void import('@/lib/console-impersonation-exit').then(
              ({ performExitConsoleImpersonation }) =>
                performExitConsoleImpersonation({
                  skipRecentImpersonationFlush: true,
                }),
            )
          }
        >
          {t('Exit')}
        </button>
      }
    >
      <>
        {t('Impersonation active. Operating as')}{' '}
        <span className="text-foreground">{t('another console user')}</span>
        {t('. Operator')}{' '}
        <span className="text-foreground">{operatorLabel}</span>.
      </>
    </HeaderAlertBar>
  )
}

function ConsoleImpersonationBannerFull({ className }: { className?: string }) {
  const t = useT()
  const { account: accountRaw } = useAuth()
  const account = accountRaw as Models.User | undefined
  const operatorSnapshot = readConsoleImpersonationOperatorSnapshot()
  const active = isConsoleImpersonationActive(
    account as Models.User & { impersonatorUserId?: string },
  )

  if (!active) return null

  const impersonatorUserId = (
    account as Models.User & { impersonatorUserId?: string }
  )?.impersonatorUserId

  const operatorLabel =
    operatorSnapshot?.name?.trim() ||
    operatorSnapshot?.email?.trim() ||
    (impersonatorUserId ? `${t('User')} ${impersonatorUserId}` : t('Operator'))

  const targetLabel =
    account?.name?.trim() ||
    account?.email?.trim() ||
    (account?.$id ? `${t('User')} ${account.$id}` : t('Console user'))

  const summary = `${t('Impersonation active. Operating as')} ${targetLabel}. ${t('Operator')} ${operatorLabel}.`
  const targetEmail = account?.email?.trim()

  const handleShare = async () => {
    if (!targetEmail || typeof window === 'undefined') return
    const url = buildConsoleImpersonationShareUrl(targetEmail, window.location)
    if (!url) return
    const copied = await copyToClipboard('Link', url, { showToast: false })
    if (copied) {
      const { toast } = await import('sonner')
      toast.success(t('Link copied'))
    }
  }

  return (
    <HeaderAlertBar
      variant="warning"
      icon={UserRound}
      role="status"
      aria-label={summary}
      className={className}
      action={
        <div className="flex w-full items-center gap-4 sm:w-auto">
          {targetEmail ? (
            <button
              type="button"
              className={headerAlertGhostButtonClass('warning')}
              aria-label={t('Copy impersonation link')}
              {...analyticsAttrs('impersonation-share')}
              onClick={() => void handleShare()}
            >
              <Share className="size-3.5 shrink-0" aria-hidden />
              {t('Share')}
            </button>
          ) : null}
          <button
            type="button"
            className={headerAlertOutlineButtonClass('warning')}
            aria-label={t('Exit impersonation')}
            onClick={() =>
              void import('@/lib/console-impersonation-exit').then(
                ({ performExitConsoleImpersonation }) =>
                  performExitConsoleImpersonation(),
              )
            }
          >
            {t('Exit')}
          </button>
        </div>
      }
    >
      <>
        {t('Impersonation active. Operating as')}{' '}
        <span className="text-foreground">{targetLabel}</span>
        {t('. Operator')}{' '}
        <span className="text-foreground">{operatorLabel}</span>.
      </>
    </HeaderAlertBar>
  )
}

export function ConsoleImpersonationBanner({
  className,
  sessionOnly = false,
}: {
  className?: string
  /**
   * No `useAuth` / `account.get` - uses session target + operator snapshot only.
   * Use on account-access-blocked and similar screens where console account APIs fail.
   */
  sessionOnly?: boolean
}) {
  if (sessionOnly) {
    return <ConsoleImpersonationBannerSession className={className} />
  }
  return <ConsoleImpersonationBannerFull className={className} />
}

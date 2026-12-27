import { useCallback, useEffect } from 'react'
import { toast } from 'sonner'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import {
  CONSOLE_ACCOUNT_ACCESS_BLOCKED,
  CONSOLE_ACCOUNT_ACCESS_BLOCKED_SELF_HOSTED,
} from '@/lib/utils/error-formatting'

/**
 * Returns a function that says the account is blocked and who to contact. A
 * provider sign-in reports the block in the page's `?error=`, so pass that to
 * show it on return. Only its type is read: anyone can put any text in a URL.
 */
export function useAccountBlockedToast(returnedError: unknown): () => void {
  const t = useT()
  const { isCloud } = useConsoleProfile()

  const showBlocked = useCallback(() => {
    const { title, message } = isCloud
      ? CONSOLE_ACCOUNT_ACCESS_BLOCKED
      : CONSOLE_ACCOUNT_ACCESS_BLOCKED_SELF_HOSTED
    toast.error(t(title), {
      id: 'account-blocked',
      description: t(message),
      duration: 10_000,
    })
  }, [isCloud, t])

  const returnedBlocked =
    typeof returnedError === 'object' &&
    returnedError !== null &&
    'type' in returnedError &&
    returnedError.type === 'user_blocked'
  useEffect(() => {
    if (returnedBlocked) showBlocked()
  }, [returnedBlocked, showBlocked])

  return showBlocked
}

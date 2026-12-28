import { useEffect } from 'react'
import { toast } from 'sonner'
import { useT } from '@/lib/i18n/translate'

/**
 * Says why a provider sign-in failed, from the `?error=` it returns with. Only
 * its type is read: anyone can put any text in a URL. `useAccountBlockedToast`
 * covers blocked accounts.
 */
export function useSignInErrorToast(returnedError: unknown): void {
  const t = useT()

  const type =
    typeof returnedError === 'object' &&
    returnedError !== null &&
    'type' in returnedError
      ? returnedError.type
      : undefined

  useEffect(() => {
    if (!type || type === 'user_blocked') return

    // The server does not link a provider to an MFA account by email alone.
    if (type === 'user_more_factors_required') {
      toast.error(t('This account uses multi-factor authentication'), {
        id: 'sign-in-error',
        description: t(
          'Sign in the way you normally do, then connect this provider in your account security settings.',
        ),
        duration: 10_000,
      })
      return
    }

    toast.error(t('Could not sign in with this provider'), {
      id: 'sign-in-error',
      description: t('Try again, or sign in another way.'),
      duration: 10_000,
    })
  }, [type, t])
}

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useRef, useState } from 'react'
import {
  createFileRoute,
  redirect,
  useNavigate,
  useRouter,
  useSearch,
} from '@tanstack/react-router'
import { z } from 'zod'
import { SignIn } from '@/components/global/auth/SignIn'
import { AuthFlowShell } from '@/components/global/auth/AuthFlowShell'
import { sdk } from '@/lib/appwrite/sdk'
import { fetchConsoleAccount } from '@/lib/console-account-get'
import { CONSOLE_ENTRY_PATH } from '@/lib/root-guest-redirect'
import { AppwriteException, OAuthProvider } from '@appwrite.io/console'
import { toast } from 'sonner'
import {
  setLastLoginMethod,
  type LoginMethod,
  type OAuthLoginMethod,
} from '@/lib/utils/auth-storage'
import {
  CONSOLE_OAUTH_PROVIDERS,
  OAUTH_LOGIN_ERROR,
} from '@/lib/utils/console-oauth'
import { isPasswordResetRequiredError } from '@/lib/utils/breached-password'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  isPasskeyAutofillAvailable,
  isPasskeyCancellation,
  isPasskeySupported,
  passkeySignInErrorMessage,
  signInWithPasskey,
} from '@/lib/passkeys'
import { useAccountBlockedToast } from '@/hooks/use-account-blocked-toast'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { pageTitle } from '@/lib/utils/page-title'
import {
  ensureConsoleAccountQueryData,
  refreshConsoleAccountAfterAuth,
  navigateToConsoleMfaAfterSession,
  isConsoleMfaRequiredError,
} from '@/lib/react-query/hooks/auth'
import {
  isValidRelativeRedirect,
  prefetchPostAuthDestination,
  requiresConsoleEmailVerification,
  resolvePostAuthRedirect,
  toRedirectNavigateOptions,
} from '@/lib/post-auth-navigation'
import { resolvePostAuthOrganizationId } from '@/lib/ensure-personal-org'
import {
  ADD_ACCOUNT_SEARCH_PARAM,
  isAddAccountSearch,
} from '@/lib/console-devices'

const searchSchema = z.object({
  redirect: z
    .string()
    .optional()
    .refine((val) => !val || isValidRelativeRedirect(val), {
      message: 'Redirect must be a relative URL',
    }),
  /** Set by the server when a provider sign-in fails. */
  error: z.unknown().optional(),
  // Operator account switching: when an operator is already signed in, this keeps
  // the sign-in form (instead of bouncing to the console) so a second account can
  // join the account switching device. See ConsoleAccountSwitcherDialog.
  // The router keeps plain search values as strings, so `?addAccount=1` arrives
  // as '1'; coerce it, and never fail the sign-in page over this flag.
  addAccount: z.coerce.number().optional().catch(undefined),
})

export const Route = createFileRoute('/_auth/sign-in')({
  component: SignInPage,
  validateSearch: searchSchema,
  // Keep the visible header stable while this link is hovered or focused.
  preload: false,
  loader: async ({ context, location }) => {
    if (typeof window === 'undefined') return
    const account = await ensureConsoleAccountQueryData(context.queryClient)
    if (account) {
      // Operator adding another account to the switcher: keep the sign-in form
      // rather than bouncing the already-signed-in operator back to the console.
      if (isAddAccountSearch(location.search)) {
        return
      }
      if (requiresConsoleEmailVerification(account)) {
        const pendingRedirect = (location.search as { redirect?: string })
          .redirect
        throw redirect({
          to: '/verify-email',
          search: pendingRedirect ? { redirect: pendingRedirect } : undefined,
          replace: true,
        })
      }
      // Already signed in: honor a console redirect (e.g. a /join invite link)
      // instead of always bouncing to the dashboard.
      const target = resolvePostAuthRedirect(
        (location.search as { redirect?: string }).redirect,
      )
      if (target) {
        throw redirect({ ...toRedirectNavigateOptions(target), replace: true })
      }
      throw redirect({ to: CONSOLE_ENTRY_PATH, replace: true })
    }
  },
  head: () => ({ meta: [{ title: pageTitle('Sign in') }] }),
})

interface PasskeyRequest {
  controller: AbortController
  /** `conditional` for the email field's autofill, `optional` for the button's prompt. */
  mediation: 'conditional' | 'optional'
  /** When the server's challenge expires, in milliseconds. */
  expire: number
  selected: boolean
}

function SignInPage() {
  const t = useT()
  const search = useSearch({ from: '/_auth/sign-in' })
  const navigate = useNavigate()
  const router = useRouter()
  const queryClient = useQueryClient()
  const showBlocked = useAccountBlockedToast(search.error)
  const [oauthLoading, setOauthLoading] = useState<OAuthLoginMethod | null>(
    null,
  )
  const [isOpeningMfa, setIsOpeningMfa] = useState(false)

  const handleOAuthLogin = async (provider: OAuthLoginMethod) => {
    setOauthLoading(provider)
    try {
      // Build success and failure URLs
      const resolvedRedirect = resolvePostAuthRedirect(search.redirect)
      const successUrl = resolvedRedirect
        ? `${window.location.origin}${resolvedRedirect}`
        : `${window.location.origin}${CONSOLE_ENTRY_PATH}`
      const failureUrl = new URL('/sign-in', window.location.origin)
      if (search.redirect) {
        failureUrl.searchParams.set('redirect', search.redirect)
      }
      // Without this, the loader sends a signed-in operator to the console before the error shows.
      if (isAddAccountSearch(search)) {
        failureUrl.searchParams.set(ADD_ACCOUNT_SEARCH_PARAM, '1')
      }

      setLastLoginMethod(provider)

      const url = await sdk.forConsole.account.createOAuth2Session({
        provider: CONSOLE_OAUTH_PROVIDERS[provider] as OAuthProvider,
        success: successUrl,
        failure: failureUrl.toString(),
      })

      if (typeof url === 'string') {
        window.location.href = url
      }
    } catch (error: unknown) {
      setOauthLoading(null)
      toast.error(getErrorMessage(error, t(OAUTH_LOGIN_ERROR[provider])))
      console.error(`${provider} OAuth error:`, error)
    }
  }

  const finishSignIn = async (method: LoginMethod) => {
    setLastLoginMethod(method)
    try {
      const account = await refreshConsoleAccountAfterAuth(queryClient)

      // Cloud requires verification before org/project APIs; send unverified
      // users to /verify-email instead of provisioning a personal org.
      if (requiresConsoleEmailVerification(account)) {
        navigate({
          to: '/verify-email',
          search: search.redirect ? { redirect: search.redirect } : undefined,
        })
        return
      }

      await prefetchPostAuthDestination(queryClient, account, search.redirect)
      await router.invalidate()
      const targetRedirect = resolvePostAuthRedirect(search.redirect)
      if (targetRedirect) {
        navigate(toRedirectNavigateOptions(targetRedirect))
      } else {
        const orgId = await resolvePostAuthOrganizationId(account)
        navigate({
          to: '/organizations/$orgId',
          params: { orgId },
          replace: true,
        })
      }
    } catch (error: unknown) {
      console.error('Post sign-in navigation error:', error)
      toast.error(
        getErrorMessage(error, t('Signed in but could not open the console')),
      )
    }
  }

  /** Returns false when the error is not an MFA challenge. */
  const openMfaIfRequired = async (error: unknown): Promise<boolean> => {
    const isMfaRequired =
      typeof error === 'object' &&
      error !== null &&
      'isMfaRequired' in error &&
      (error as { isMfaRequired?: boolean }).isMfaRequired === true
    if (!isMfaRequired && !isConsoleMfaRequiredError(error)) return false

    setIsOpeningMfa(true)
    try {
      await navigateToConsoleMfaAfterSession(
        queryClient,
        navigate,
        search.redirect,
      )
    } catch (navigationError: unknown) {
      setIsOpeningMfa(false)
      toast.error(
        getErrorMessage(navigationError, t('Could not open MFA verification')),
      )
    }
    return true
  }

  const signInMutation = useMutation({
    mutationFn: async (data: { email: string; password: string }) => {
      try {
        await sdk.forConsole.account.createEmailPasswordSession({
          email: data.email,
          password: data.password,
        })

        // Detect MFA. Force a fresh fetch so it can't replay the guest account.get
        // the _auth loader fires on load (cached/in-flight 401 "missing scopes
        // account") - a race password managers hit by autofilling and submitting
        // before that guest request settled.
        await fetchConsoleAccount({ force: true })
      } catch (error: unknown) {
        // Check for MFA requirement - this is the key check
        if (
          error instanceof AppwriteException &&
          error.type === 'user_more_factors_required'
        ) {
          // Re-throw with a special marker so onError can handle it
          throw { ...error, isMfaRequired: true }
        }
        // Re-throw other errors
        throw error
      }
    },
    // Only called if account.get() succeeds (no MFA required)
    onSuccess: () => finishSignIn('email'),
    onError: async (error: unknown, { email }) => {
      if (await openMfaIfRequired(error)) return

      if (isPasswordResetRequiredError(error)) {
        navigate({ to: '/recovery', search: { email, reason: 'breached' } })
        return
      }

      if (error instanceof AppwriteException && error.type === 'user_blocked') {
        showBlocked()
        return
      }

      // Show error for other failures
      toast.error(getErrorMessage(error, t('Failed to sign in')))
      console.error('Sign in error:', error)
    },
  })

  const [passkeySelected, setPasskeySelected] = useState(false)
  const passkeyRequest = useRef<PasskeyRequest | null>(null)
  const passkeyRateLimited = useRef(false)

  // Autofill offers the console's passkeys in the email field's suggestions,
  // and shows nothing until one exists. The button opens the browser's prompt.
  const passkeySignInMutation = useMutation({
    mutationFn: async (request: PasskeyRequest) => {
      const token = await signInWithPasskey({
        mediation: request.mediation,
        signal: request.controller.signal,
        onChallenge: (expire) => {
          request.expire = Date.parse(expire) || Number.POSITIVE_INFINITY
        },
        onSelected: () => {
          request.selected = true
          setPasskeySelected(true)
        },
      })
      // A passkey session already satisfies MFA, so finishSignIn's account
      // refresh is the only account.get needed.
      await sdk.forConsole.account.createSession({
        tokenId: token.$id,
        secret: token.secret,
      })
    },
    onSuccess: () => finishSignIn('passkey'),
    onError: async (error: unknown, request: PasskeyRequest) => {
      // A newer request replaced this one and owns the state now.
      if (passkeyRequest.current !== request) return
      passkeyRequest.current = null
      setPasskeySelected(false)
      if (error instanceof AppwriteException && error.code === 429) {
        passkeyRateLimited.current = true
      }
      if (isPasskeyCancellation(error)) return
      if (await openMfaIfRequired(error)) return
      // Autofill starts before any choice, so stay quiet until the user has picked a passkey.
      if (request.mediation === 'conditional' && !request.selected) return

      if (error instanceof AppwriteException && error.type === 'user_blocked') {
        showBlocked()
        return
      }

      toast.error(
        passkeySignInErrorMessage(error, t) ??
          getErrorMessage(error, t('Failed to sign in with a passkey')),
      )
      console.error('Passkey sign in error:', error)
    },
  })
  const { mutate: mutatePasskeySignIn } = passkeySignInMutation

  // Starts the autofill request, or replaces one that ended or whose challenge
  // expired, so the email field keeps offering passkeys after an error or a wait.
  const startPasskeyAutofill = useCallback(() => {
    if (passkeyRateLimited.current) return
    const current = passkeyRequest.current
    if (current && (current.selected || Date.now() < current.expire)) return
    current?.controller.abort()
    const request: PasskeyRequest = {
      controller: new AbortController(),
      mediation: 'conditional',
      expire: Number.POSITIVE_INFINITY,
      selected: false,
    }
    passkeyRequest.current = request
    mutatePasskeySignIn(request)
  }, [mutatePasskeySignIn])

  // Runs for everyone: the page cannot know the user yet, and the browser only
  // offers a passkey it already holds for the console.
  const { features } = useConsoleProfile()
  const [passkeySupported, setPasskeySupported] = useState(false)
  const [passkeyAutofill, setPasskeyAutofill] = useState(false)
  useEffect(() => {
    if (!features.accountPasskeys) return
    let active = true
    setPasskeySupported(isPasskeySupported())
    void isPasskeyAutofillAvailable().then((available) => {
      if (!active || !available) return
      setPasskeyAutofill(true)
      startPasskeyAutofill()
    })
    return () => {
      active = false
      passkeyRequest.current?.controller.abort()
      passkeyRequest.current = null
    }
  }, [features.accountPasskeys, startPasskeyAutofill])

  // The browser runs one passkey request at a time, so the prompt replaces the
  // autofill request, and autofill comes back if the prompt ends without a session.
  const handlePasskeySignIn = () => {
    passkeyRequest.current?.controller.abort()
    const request: PasskeyRequest = {
      controller: new AbortController(),
      mediation: 'optional',
      expire: Number.POSITIVE_INFINITY,
      selected: false,
    }
    passkeyRequest.current = request
    setPasskeySelected(true)
    mutatePasskeySignIn(request, {
      onError: () => {
        if (passkeyAutofill) startPasskeyAutofill()
      },
    })
  }

  const passkeyBusy = passkeySignInMutation.isPending && passkeySelected

  return (
    <AuthFlowShell width="illustration">
      <SignIn
        mode="sign-in"
        onSubmit={(data) => signInMutation.mutate(data)}
        onOAuthLogin={features.accountOAuth ? handleOAuthLogin : undefined}
        onPasskeyAutofill={
          features.accountPasskeys && passkeyAutofill
            ? startPasskeyAutofill
            : undefined
        }
        onPasskeySignIn={
          features.accountPasskeys && passkeySupported
            ? handlePasskeySignIn
            : undefined
        }
        // Everyone on Cloud can sign in with SSO; `/sso` is gated the same way.
        showSSO={features.sso}
        isLoading={signInMutation.isPending || passkeyBusy || isOpeningMfa}
        oauthLoading={oauthLoading}
        redirect={search.redirect}
      />
    </AuthFlowShell>
  )
}

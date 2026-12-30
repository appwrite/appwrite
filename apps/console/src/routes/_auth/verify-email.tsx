import { useEventCallback } from '@/hooks/use-event-callback'
import { useEffect, useState } from 'react'
import {
  useIsMutating,
  useMutation,
  useQueryClient,
} from '@tanstack/react-query'
import {
  createFileRoute,
  redirect,
  useNavigate,
  useSearch,
} from '@tanstack/react-router'
import { z } from 'zod'
import { AuthFlowAccountSwitcher } from '@/components/global/auth/AuthFlowAccountSwitcher'
import { AuthFlowShell } from '@/components/global/auth/AuthFlowShell'
import { VerifyEmail } from '@/components/global/auth/VerifyEmail'
import { sdk } from '@/lib/appwrite/sdk'
import { AppwriteException } from '@appwrite.io/console'
import { toast } from 'sonner'
import { useT } from '@/lib/i18n/translate'
import { pageTitle } from '@/lib/utils/page-title'
import { resolvePostAuthOrganizationId } from '@/lib/ensure-personal-org'
import {
  ensureConsoleAccountQueryData,
  refreshConsoleAccountAfterAuth,
  syncConsoleAccountAfterMutation,
} from '@/lib/react-query/hooks/auth'
import { CONSOLE_ENTRY_PATH } from '@/lib/root-guest-redirect'
import {
  isValidRelativeRedirect,
  prefetchPostAuthDestination,
  requiresConsoleEmailVerification,
  resolvePostAuthRedirect,
  toRedirectNavigateOptions,
} from '@/lib/post-auth-navigation'
import { measureOpenAiAdsRegistrationCompleted } from '@/lib/openai-ads'
import { hasConsoleImpersonationSessionTarget } from '@/lib/console-impersonation'
import { useRouter } from '@tanstack/react-router'

const searchSchema = z.object({
  redirect: z
    .string()
    .optional()
    .refine((val) => !val || isValidRelativeRedirect(val), {
      message: 'Redirect must be a relative URL',
    }),
  userId: z.string().optional(),
  secret: z.string().optional(),
  expire: z.string().optional(),
})

function isInvalidTokenError(error: unknown): boolean {
  return (
    error instanceof AppwriteException && error.type === 'user_invalid_token'
  )
}

/**
 * Secrets already submitted in this page session. A per-component ref does not
 * survive the remount that follows `router.invalidate()`, so the spent secret
 * was submitted a second time and the server answered `user_invalid_token` -
 * reporting failure for a verification that had in fact just succeeded.
 */
const attemptedSecrets = new Set<string>()

/** When the link was last mailed, kept per tab so a remount or reload neither mails another link nor resets the wait. */
const sentKey = (accountId: string) => `verify-email-sent:${accountId}`
const RESEND_MUTATION_KEY = ['account', 'verification', 'email']

/** One verification email per minute, as Supabase and Clerk allow. */
const RESEND_COOLDOWN_MS = 60_000

function readSentAt(accountId: string): number | null {
  const value = Number(sessionStorage.getItem(sentKey(accountId)))
  return Number.isFinite(value) && value > 0 ? value : null
}

/**
 * Seconds until another verification email may be sent. Every send starts the
 * wait, including the automatic one when the page opens.
 */
function useResendCooldown(accountId: string | undefined) {
  const [sentAt, setSentAt] = useState<number | null>(() =>
    accountId && typeof window !== 'undefined' ? readSentAt(accountId) : null,
  )
  const [now, setNow] = useState(() => Date.now())

  const secondsLeft =
    sentAt === null
      ? 0
      : Math.max(0, Math.ceil((sentAt + RESEND_COOLDOWN_MS - now) / 1000))
  const isCoolingDown = secondsLeft > 0

  useEffect(() => {
    if (!isCoolingDown) return
    const timer = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(timer)
  }, [isCoolingDown])

  const start = () => {
    if (!accountId) return
    const at = Date.now()
    sessionStorage.setItem(sentKey(accountId), String(at))
    setSentAt(at)
    setNow(at)
  }

  const clear = () => {
    if (!accountId) return
    sessionStorage.removeItem(sentKey(accountId))
    setSentAt(null)
  }

  return { secondsLeft, start, clear }
}

/** Parse userId and secret from the current URL (used when following email link) so long tokens are not altered by router. */
function getVerificationParamsFromUrl(): {
  userId: string
  secret: string
} | null {
  if (typeof window === 'undefined') return null
  const params = new URLSearchParams(window.location.search)
  const userId = params.get('userId')
  const secret = params.get('secret')
  if (userId && secret) return { userId, secret }
  return null
}

export const Route = createFileRoute('/_auth/verify-email')({
  component: VerifyEmailPage,
  validateSearch: searchSchema,
  loader: async ({ context, location }) => {
    if (typeof window === 'undefined') return

    const params = getVerificationParamsFromUrl()
    const account = await ensureConsoleAccountQueryData(context.queryClient)

    // Email link confirmations can complete without an active session.
    if (params) return

    if (!account) {
      const pendingRedirect = (location.search as { redirect?: string })
        .redirect
      throw redirect({
        to: '/sign-in',
        search: {
          redirect: pendingRedirect || '/verify-email',
        },
        replace: true,
      })
    }

    // Already verified, including in another tab: resume the pending flow.
    if (!requiresConsoleEmailVerification(account)) {
      const targetRedirect = resolvePostAuthRedirect(
        (location.search as { redirect?: string }).redirect,
      )
      if (targetRedirect) {
        throw redirect({
          ...toRedirectNavigateOptions(targetRedirect),
          replace: true,
        })
      }
      throw redirect({ to: CONSOLE_ENTRY_PATH, replace: true })
    }

    return { accountId: account.$id, isEmailMissing: !account.email }
  },
  head: () => ({ meta: [{ title: pageTitle('Verify your email') }] }),
})

function VerifyEmailPage() {
  const t = useT()
  const search = useSearch({ from: '/_auth/verify-email' })
  const loaderData = Route.useLoaderData()
  const accountId = loaderData?.accountId
  const navigate = useNavigate()
  const router = useRouter()
  const queryClient = useQueryClient()

  const confirmMutation = useMutation({
    mutationFn: async (params: { userId: string; secret: string }) => {
      await sdk.forConsole.account.updateEmailVerification({
        userId: params.userId,
        secret: params.secret,
      })
    },
    onSuccess: async (_data, variables) => {
      toast.success(t('Email verified successfully'))
      try {
        const account = await refreshConsoleAccountAfterAuth(queryClient)
        measureOpenAiAdsRegistrationCompleted(
          account?.$id ?? variables.userId,
          {
            email: account?.email,
            phone: account?.phone,
          },
        )
        await prefetchPostAuthDestination(queryClient, account, search.redirect)
        await router.invalidate()

        // If we're headed to a specific destination (e.g. an OAuth2
        // consent/device flow), go straight there without provisioning a
        // personal org/project - provisioning throws on single-tenant
        // profiles and would otherwise drop the pending authorization.
        const targetRedirect = resolvePostAuthRedirect(search.redirect)
        if (targetRedirect) {
          navigate(toRedirectNavigateOptions(targetRedirect))
          return
        }

        const orgId = await resolvePostAuthOrganizationId(account)
        navigate({
          to: '/organizations/$orgId',
          params: { orgId },
          replace: true,
        })
      } catch {
        measureOpenAiAdsRegistrationCompleted(variables.userId)
        navigate({ to: CONSOLE_ENTRY_PATH })
      }
    },
    onError: async (error: unknown) => {
      // A rejected token does not prove the address is unverified: whatever
      // consumes the secret first (a duplicate submit, a link scanner, an
      // earlier click) leaves the account verified and the token spent. Trust
      // the account over the token before reporting a failure.
      if (isInvalidTokenError(error)) {
        try {
          const account = await refreshConsoleAccountAfterAuth(queryClient)
          if (account?.emailVerification) {
            toast.success(t('Email verified successfully'))
            measureOpenAiAdsRegistrationCompleted(account.$id, {
              email: account.email,
              phone: account.phone,
            })
            await router.invalidate()
            const targetRedirect = resolvePostAuthRedirect(search.redirect)
            if (targetRedirect) {
              navigate({
                ...toRedirectNavigateOptions(targetRedirect),
                replace: true,
              })
              return
            }
            navigate({ to: CONSOLE_ENTRY_PATH })
            return
          }
        } catch {
          // Fall through and report the original failure.
        }
      }

      const message =
        error instanceof AppwriteException
          ? error.message
          : t('Verification link is invalid or has expired.')
      toast.error(message)
    },
  })

  // Opened from the email link, the loader has no account; the link names it.
  const cooldown = useResendCooldown(
    accountId ?? getVerificationParamsFromUrl()?.userId,
  )

  const resendMutation = useMutation({
    mutationKey: RESEND_MUTATION_KEY,
    mutationFn: async () => {
      // Preserve the pending destination (e.g. an OAuth2 consent/device flow)
      // so the resent link returns the user to it after verification.
      const origin = typeof window !== 'undefined' ? window.location.origin : ''
      const redirectParam = search.redirect
        ? `?redirect=${encodeURIComponent(search.redirect)}`
        : ''
      const url = `${origin}/verify-email${redirectParam}`
      return await sdk.forConsole.account.createEmailVerification({ url })
    },
    onSuccess: () => {
      toast.success(t('Verification email sent'))
    },
    onError: (error: unknown) => {
      // Nothing was sent, so let the user retry right away.
      cooldown.clear()
      const message =
        error instanceof AppwriteException
          ? error.message
          : t('Failed to send verification email')
      toast.error(message)
    },
  })

  // The wait starts before the request, synchronously, so neither a burst of
  // clicks nor a second mount can send another email while one is in flight.
  const sendVerification = useEventCallback(() => {
    cooldown.start()
    resendMutation.mutate()
  })

  // A mistyped address leaves no way to receive the link, so the account can
  // move to another one here; the new address gets its own link at once.
  const changeEmailMutation = useMutation({
    mutationFn: async (params: { email: string; password: string }) => {
      return await sdk.forConsole.account.updateEmail(params)
    },
    onSuccess: (updatedAccount, { email }) => {
      syncConsoleAccountAfterMutation(queryClient, {
        apiResult: updatedAccount,
        patch: { email },
      })
      toast.success(t('Email has been updated'))
      cooldown.clear()
      sendVerification()
    },
    onError: (error: unknown) => {
      const message =
        error instanceof AppwriteException
          ? error.message
          : t('Failed to update email')
      toast.error(message)
    },
  })

  // The loader's answer is from before the address was added here.
  const isEmailMissing =
    Boolean(loaderData?.isEmailMissing) && !changeEmailMutation.isSuccess

  // A remount gives this component a new observer that reports an in-flight
  // send as idle, so the button reads pending state from the mutation cache.
  const isResending = useIsMutating({ mutationKey: RESEND_MUTATION_KEY }) > 0

  // Sign-up, OAuth2 and sign-in all land here, so this page sends the link;
  // impersonators cannot write to the account. Without an address there is
  // nowhere to send it until one is added.
  useEffect(() => {
    if (!accountId || isEmailMissing || readSentAt(accountId) !== null) return
    if (hasConsoleImpersonationSessionTarget()) return
    sendVerification()
  }, [accountId, isEmailMissing, sendVerification])

  // When landing with userId + secret (from email link), confirm and redirect.
  // Read from URL directly so the long secret is not altered by router/search parsing.
  const { mutate: confirmEmail } = confirmMutation
  useEffect(() => {
    const params = getVerificationParamsFromUrl()
    if (params && !attemptedSecrets.has(params.secret)) {
      attemptedSecrets.add(params.secret)
      confirmEmail(params)
    }
  }, [confirmEmail])

  const urlParams =
    typeof window !== 'undefined' ? getVerificationParamsFromUrl() : null
  const isConfirming = Boolean(urlParams) && confirmMutation.isPending

  if (isConfirming) {
    return (
      <AuthFlowShell
        width="illustration"
        accountSwitcher={<AuthFlowAccountSwitcher />}
      >
        <VerifyEmail status="confirming" />
      </AuthFlowShell>
    )
  }

  return (
    <AuthFlowShell
      width="illustration"
      accountSwitcher={<AuthFlowAccountSwitcher />}
    >
      <VerifyEmail
        onResend={isEmailMissing ? undefined : sendVerification}
        onChangeEmail={
          hasConsoleImpersonationSessionTarget()
            ? undefined
            : changeEmailMutation.mutateAsync
        }
        isEmailMissing={isEmailMissing}
        isResendLoading={isResending}
        resendCooldown={cooldown.secondsLeft}
        redirect={search.redirect}
      />
    </AuthFlowShell>
  )
}

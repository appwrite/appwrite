import { useEffect, useRef, useState } from 'react'
import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Loader2, MonitorSmartphone } from 'lucide-react'
import { AppwriteException } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { AuthFlowAccountSwitcher } from '@/components/global/auth/AuthFlowAccountSwitcher'
import {
  AuthFlowNarrowCard,
  authFlowOAuthNarrowCardContentClassName,
} from '@/components/global/auth/AuthFlowCard'
import { AuthFlowHeaderIcon } from '@/components/global/auth/AuthFlowHeaderIcon'
import { AuthFlowShell } from '@/components/global/auth/AuthFlowShell'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import {
  OAuth2ConsentCard,
  type OAuth2Flow,
} from '@/components/global/auth/OAuth2ConsentCard'
import { OAuth2OutcomeCard } from '@/components/global/auth/OAuth2OutcomeCard'
import {
  OAUTH2_DEVICE_CODE_MIN_LENGTH,
  OAuth2DeviceCodeInput,
  normalizeUserCode,
} from '@/components/global/auth/OAuth2DeviceCodeInput'
import { getOAuth2App } from '@/lib/oauth2/cimd'
import { provisionOrganizationForAuthorization } from '@/lib/post-auth-navigation'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { pageTitle } from '@/lib/utils/page-title'

const searchSchema = (
  search: Record<string, unknown>,
): { user_code?: string } => ({
  user_code:
    typeof search.user_code === 'string' ? search.user_code : undefined,
})

export const Route = createFileRoute('/_auth/oauth2/device')({
  component: OAuth2DevicePage,
  validateSearch: searchSchema,
  head: () => ({ meta: [{ title: pageTitle('Connect a device') }] }),
})

type Phase = 'loading' | 'enter-code' | 'consent' | 'approved' | 'denied'

const DEVICE_FLOW: OAuth2Flow = 'device'

function OAuth2DevicePage() {
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const search = Route.useSearch()
  const [phase, setPhase] = useState<Phase>('loading')
  const [account, setAccount] =
    useState<Models.User<Models.Preferences> | null>(null)
  const [code, setCode] = useState(normalizeUserCode(search.user_code ?? ''))
  const [grant, setGrant] = useState<Models.Oauth2Grant | null>(null)
  const [app, setApp] = useState<Models.App | null>(null)
  const [error, setError] = useState<string | null>(null)
  const hasPrefilledCode = Boolean(normalizeUserCode(search.user_code ?? ''))

  // The code the page is currently acting on. Set synchronously at the two
  // points it can change - on submit (below) and on a URL `user_code` change
  // (sync effect) - so a `createGrant` that resolves after the user moved to a
  // different code is ignored, without depending on render/effect timing.
  const activeCodeRef = useRef(code)

  const submitMutation = useMutation({
    mutationFn: async (userCode: string) => {
      const loadedGrant = await sdk.forConsole.oauth2.createGrant({
        userCode,
      })
      const loadedApp = await getOAuth2App(loadedGrant.appId)
      return { loadedGrant, loadedApp }
    },
    onSuccess: ({ loadedGrant, loadedApp }, userCode) => {
      // Drop results from a submission the user has since navigated away from.
      if (userCode !== activeCodeRef.current) return
      setGrant(loadedGrant)
      setApp(loadedApp)
      setError(null)
      setPhase('consent')
    },
    onError: (e: unknown, userCode) => {
      if (userCode !== activeCodeRef.current) return
      if (
        e instanceof AppwriteException &&
        e.type === 'oauth2_invalid_user_code'
      ) {
        setError(
          t(
            'That code is invalid or has expired. Check your device and try again.',
          ),
        )
      } else {
        setError(getErrorMessage(e, t('Could not verify that code.')))
      }
      setPhase('enter-code')
    },
  })

  useEffect(() => {
    let cancelled = false

    async function init() {
      const loggedInAccount = (await sdk.forConsole.account
        .get()
        .catch(() => null)) as Models.User<Models.Preferences> | null
      if (cancelled) return

      if (!loggedInAccount) {
        navigate({
          to: '/sign-in',
          search: {
            redirect: window.location.pathname + window.location.search,
          },
          replace: true,
        })
        return
      }

      setAccount(loggedInAccount)
      // Always show the code (prefilled from the URL or typed) so the user can
      // confirm it matches their device before exchanging it - never auto-submit.
      setPhase('enter-code')
    }

    void init()
    return () => {
      cancelled = true
    }
  }, [navigate])

  // Keep the shown code in sync with the URL's `user_code` while this route
  // stays mounted (e.g. the user follows a fresh `verification_uri_complete`
  // link, or navigates back to the bare `/oauth2/device`). Any change means a
  // different request, so drop the loaded grant and return to confirmation
  // rather than showing or approving the previous code - including when the
  // code is removed entirely.
  const previousUrlCode = useRef(search.user_code)
  const { reset: resetSubmission } = submitMutation
  useEffect(() => {
    if (previousUrlCode.current === search.user_code) return
    previousUrlCode.current = search.user_code
    const next = normalizeUserCode(search.user_code ?? '')
    if (next === code) return
    // Update the gate synchronously (not via the passive ref-sync effect on the
    // next render) so a `createGrant` for the old code that resolves in this
    // window is rejected by onSuccess instead of pushing the page into consent.
    activeCodeRef.current = next
    setCode(next)
    setGrant(null)
    setApp(null)
    setError(null)
    // Clear any in-flight submission for the previous code; its result is also
    // gated by activeCodeRef in case it resolves after this.
    resetSubmission()
    setPhase((current) => (current === 'loading' ? current : 'enter-code'))
  }, [search.user_code, code, resetSubmission])

  const handleSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    const normalized = normalizeUserCode(code)
    if (normalized.length < OAUTH2_DEVICE_CODE_MIN_LENGTH) return
    setError(null)
    // Mark this as the active submission so onSuccess accepts its result.
    activeCodeRef.current = normalized
    submitMutation.mutate(normalized)
  }

  // Started while the person confirms the code, so it is done before they approve.
  useEffect(() => {
    if (account)
      void provisionOrganizationForAuthorization(queryClient, account)
  }, [account, queryClient])

  const accountLabel = account?.email || account?.name || undefined
  const accountSwitcher = accountLabel ? (
    <AuthFlowAccountSwitcher accountLabel={accountLabel} />
  ) : null

  return (
    <AuthFlowShell
      width="narrow"
      showLegal={false}
      accountSwitcher={accountSwitcher}
    >
      {phase === 'loading' && (
        <AuthFlowNarrowCard
          contentClassName={authFlowOAuthNarrowCardContentClassName}
        >
          <div className="flex flex-col items-center py-8 text-center">
            <Loader2 className="h-8 w-8 animate-spin text-muted-foreground motion-reduce:animate-none" />
          </div>
        </AuthFlowNarrowCard>
      )}

      {phase === 'enter-code' && (
        <AuthFlowNarrowCard
          contentClassName={authFlowOAuthNarrowCardContentClassName}
        >
          <form onSubmit={handleSubmit} className="space-y-6">
                <div className="flex flex-col items-center gap-4 text-center">
                  <AuthFlowHeaderIcon icon={MonitorSmartphone} />
                  <div className="space-y-1">
                    <h1 className="text-2xl font-semibold tracking-tight">
                      {hasPrefilledCode
                        ? t('Confirm your code')
                        : t('Connect a device')}
                    </h1>
                    <p className="text-muted-foreground text-[13px] leading-relaxed">
                      {hasPrefilledCode
                        ? t(
                            'Make sure this matches the code shown on your device, then continue.',
                          )
                        : t('Enter the code shown on your device to continue.')}
                    </p>
                  </div>
                </div>

                <div className="space-y-3">
                  <Label htmlFor="user-code">{t('Device code')}</Label>
                  <OAuth2DeviceCodeInput
                    id="user-code"
                    value={code}
                    onChange={(next) => {
                      setCode(next)
                      setError(null)
                    }}
                    autoFocus
                    disabled={submitMutation.isPending}
                    aria-invalid={Boolean(error)}
                  />
                  {error && (
                    <p className="text-destructive text-[13px]">{error}</p>
                  )}
                </div>

                <div className="flex flex-col gap-2">
                  <Button
                    type="submit"
                    variant="brandCta"
                    className="w-full"
                    disabled={
                      code.length < OAUTH2_DEVICE_CODE_MIN_LENGTH ||
                      submitMutation.isPending
                    }
                  >
                    {t('Continue')}
                  </Button>
                </div>
              </form>
        </AuthFlowNarrowCard>
      )}

      {phase === 'consent' && grant && app && (
        <OAuth2ConsentCard
          grant={grant}
          app={app}
          flow={DEVICE_FLOW}
          onDone={(outcome) =>
            setPhase(outcome === 'approved' ? 'approved' : 'denied')
          }
        />
      )}

      {(phase === 'approved' || phase === 'denied') && (
        <OAuth2OutcomeCard
          outcome={phase}
          flow={DEVICE_FLOW}
          app={app}
        />
      )}
    </AuthFlowShell>
  )
}

'use client'

import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import * as z from 'zod'
import { useEffect, useState, type ReactNode } from 'react'
import { useLocation } from '@tanstack/react-router'
import { AppwriteException, ID } from '@appwrite.io/console'
import { Bug, Eye, EyeOff, Fingerprint, KeyRound } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Form,
  FormControl,
  FormField,
  FormItem,
  FormLabel,
  FormMessage,
} from '@/components/ui/form'
import { Input } from '@/components/ui/input'
import { Link } from '@tanstack/react-router'
import {
  AuthFlowDescription,
  AuthFlowIllustrationCard,
  AuthFlowTitle,
} from '@/components/global/auth/AuthFlowCard'
import { AuthFlowIllustrationColumn } from '@/components/global/auth/AuthFlowShell'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useDebugMode } from '@/components/global/providers/DebugMode'
import { sdk } from '@/lib/appwrite/sdk'
import {
  getLastLoginMethod,
  isOAuthLoginMethod,
  type LoginMethod,
  type OAuthLoginMethod,
} from '@/lib/utils/auth-storage'
import { DEFAULT_CONSOLE_OAUTH_LOGIN } from '@/lib/utils/console-oauth'
import { isBreachedPasswordError } from '@/lib/utils/breached-password'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT, type Translator } from '@/lib/i18n/translate'
import { BitbucketIcon, GitHubIcon, GitLabIcon } from '@/lib/vcs/providers'

function ChatGPTIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 150 150"
      fill="currentColor"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden
    >
      <path d="M132.17,62.55c3.02-9.09,1.97-19.04-2.87-27.3-7.28-12.67-21.91-19.19-36.19-16.12-12.45-13.85-33.77-14.98-47.62-2.53-4.4,3.95-7.67,8.99-9.51,14.61-9.38,1.92-17.48,7.8-22.23,16.12-7.36,12.65-5.69,28.61,4.13,39.46-3.03,9.09-1.99,19.04,2.84,27.3,7.29,12.67,21.93,19.19,36.22,16.12,6.36,7.16,15.49,11.23,25.07,11.18,14.64,.01,27.62-9.44,32.09-23.38,9.38-1.93,17.48-7.8,22.23-16.12,7.27-12.63,5.59-28.5-4.16-39.33Zm-50.16,70.1c-5.85,0-11.51-2.04-15.99-5.79l.79-.45,26.57-15.34c1.35-.79,2.17-2.23,2.18-3.79v-37.46l11.23,6.5c.11,.06,.19,.16,.21,.29v31.04c-.03,13.79-11.2,24.96-24.99,24.99Zm-53.71-22.94c-2.93-5.06-3.98-10.99-2.97-16.76l.79,.47,26.59,15.34c1.34,.79,3,.79,4.34,0l32.49-18.73v12.97c0,.14-.07,.26-.18,.34l-26.91,15.52c-11.96,6.89-27.24,2.79-34.14-9.15Zm-7-57.87c2.95-5.09,7.61-8.98,13.15-10.97v31.57c-.02,1.55,.81,2.99,2.16,3.76l32.33,18.65-11.23,6.5c-.12,.07-.27,.07-.39,0l-26.86-15.49c-11.93-6.92-16.03-22.18-9.15-34.14v.13Zm92.28,21.44l-32.43-18.83,11.21-6.47c.12-.07,.27-.07,.39,0l26.86,15.52c11.95,6.9,16.05,22.18,9.15,34.13-2.9,5.03-7.47,8.9-12.92,10.93v-31.57c-.05-1.55-.91-2.96-2.26-3.71Zm11.18-16.81l-.79-.47-26.54-15.47c-1.35-.79-3.02-.79-4.37,0l-32.46,18.73v-12.97c-.01-.13,.05-.27,.16-.34l26.86-15.49c11.97-6.9,27.27-2.78,34.16,9.19,2.91,5.06,3.97,10.97,2.98,16.72v.11Zm-70.29,22.99l-11.23-6.47c-.11-.07-.19-.18-.21-.32v-30.96c.02-13.82,11.23-25,25.05-24.98,5.83,0,11.48,2.05,15.96,5.78l-.79,.45-26.57,15.34c-1.35,.79-2.17,2.23-2.18,3.79l-.03,37.38Zm6.1-13.15l14.47-8.34,14.49,8.34v16.68l-14.44,8.34-14.49-8.34-.03-16.68Z" />
    </svg>
  )
}

// Google's standard four-color "G"; its branding rules forbid a monochrome one.
function GoogleIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 48 48"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden
    >
      <path
        fill="#EA4335"
        d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
      />
      <path
        fill="#4285F4"
        d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
      />
      <path
        fill="#FBBC05"
        d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
      />
      <path
        fill="#34A853"
        d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
      />
    </svg>
  )
}

function Divider({ children }: { children: ReactNode }) {
  return (
    <div className="relative">
      <div className="absolute inset-0 flex items-center">
        <span className="w-full border-t" />
      </div>
      <div className="relative flex justify-center text-xs uppercase">
        <span className="bg-card px-2 text-muted-foreground">{children}</span>
      </div>
    </div>
  )
}

function LastUsedBadge({ children }: { children: ReactNode }) {
  return (
    <span className="absolute -top-2 start-3 bg-foreground text-background text-[10px] font-medium px-1.5 py-0.5 rounded border border-border z-10">
      {children}
    </span>
  )
}

const DEMO_USER_EMAIL = 'dev@appwrite.io'
const DEMO_USER_PASSWORD = 'appwritedev'
const DEMO_USER_NAME = 'Demo'

function isAccountAlreadyExistsError(error: unknown): boolean {
  if (!(error instanceof AppwriteException)) return false
  return (
    error.code === 409 ||
    error.type === 'user_already_exists' ||
    error.type === 'user_email_already_exists'
  )
}

const createLoginSchema = (t: Translator) =>
  z.object({
    email: z.string().email(t('Please enter a valid email address')),
    password: z.string().min(1, t('Password is required')),
  })

const createSignUpSchema = (t: Translator) =>
  z.object({
    name: z.string().min(2, t('Name must be at least 2 characters')),
    email: z.string().email(t('Please enter a valid email address')),
    password: z.string().min(8, t('Password must be at least 8 characters')),
  })

type FormValues = {
  email: string
  password: string
  name?: string
}

export type SignInSubmitOptions = {
  skipAccountCreate?: boolean
}

/** Accordion row. Google sits on its own full-width row above it. */
const VCS_OAUTH_PROVIDERS: {
  id: OAuthLoginMethod
  Icon: (props: { className?: string }) => ReactNode
}[] = [
  { id: 'github', Icon: GitHubIcon },
  { id: 'gitlab', Icon: GitLabIcon },
  { id: 'bitbucket', Icon: BitbucketIcon },
]

const OAUTH_EASE = 'cubic-bezier(0.22, 1, 0.36, 1)'
const OAUTH_ACCORDION_STYLES = `
.oauth-login-row {
  display: flex;
  width: 100%;
  gap: 0.5rem;
  container-type: inline-size;
  container-name: oauth-login;
}
.oauth-login-row > * {
  flex: 0 1 2.25rem;
  min-width: 2.25rem;
  overflow: visible;
  transition: flex-grow 480ms ${OAUTH_EASE};
}
.oauth-login-row > .is-expanded {
  flex-grow: 1;
}
.oauth-login-label {
  display: grid;
  min-width: 0;
  grid-template-columns: 0fr;
  transition: grid-template-columns 480ms ${OAUTH_EASE} 160ms;
}
.oauth-login-label > span {
  min-width: 0;
  overflow: hidden;
}
.oauth-login-label-text {
  display: block;
  white-space: nowrap;
  padding-inline-start: 0.375rem;
  opacity: 0;
  transition-property: opacity;
  transition-duration: 160ms;
  transition-timing-function: ease;
  transition-delay: 0s;
}
.oauth-login-row > .is-expanded .oauth-login-label {
  grid-template-columns: 1fr;
  transition: grid-template-columns 480ms ${OAUTH_EASE};
}
.oauth-login-row > .is-expanded .oauth-login-label-text {
  opacity: 1;
  transition-property: opacity;
  transition-duration: 240ms;
  transition-timing-function: ease;
  transition-delay: 320ms;
}
.oauth-login-label-short {
  display: none;
}
@container oauth-login (max-width: 22rem) {
  .oauth-login-label-full {
    display: none;
  }
  .oauth-login-label-short {
    display: inline;
  }
}
.oauth-last-used {
  position: absolute;
  inset: 0;
  z-index: 10;
  pointer-events: none;
}
.oauth-last-used-dot,
.oauth-last-used-pill {
  position: absolute;
  transition: opacity 180ms ease;
}
.oauth-last-used-dot {
  top: -3px;
  inset-inline-end: -3px;
  width: 8px;
  height: 8px;
  border-radius: 999px;
  background: var(--foreground);
  box-shadow: 0 0 0 2px var(--card);
  opacity: 1;
}
.oauth-last-used-pill {
  top: -8px;
  inset-inline-start: 6px;
  padding: 2px 6px;
  border-radius: 4px;
  border: 1px solid var(--border);
  background: var(--foreground);
  color: var(--background);
  font-size: 10px;
  font-weight: 500;
  line-height: 1.2;
  white-space: nowrap;
  opacity: 0;
}
.oauth-login-row > .is-expanded [data-last-used] .oauth-last-used-dot {
  opacity: 0;
}
.oauth-login-row > .is-expanded [data-last-used] .oauth-last-used-pill {
  opacity: 1;
}
@media (prefers-reduced-motion: reduce) {
  .oauth-login-row > *,
  .oauth-login-label,
  .oauth-login-label-text,
  .oauth-last-used-dot,
  .oauth-last-used-pill {
    transition: none;
  }
}
`

function oauthProviderName(provider: OAuthLoginMethod, t: Translator) {
  if (provider === 'google') return t('Google')
  if (provider === 'gitlab') return t('GitLab')
  if (provider === 'bitbucket') return t('Bitbucket')
  if (provider === 'chatgpt') return t('ChatGPT')
  return t('GitHub')
}

function oauthProviderLabel(
  provider: OAuthLoginMethod,
  mode: 'sign-in' | 'sign-up',
  t: Translator,
) {
  if (mode === 'sign-up') {
    if (provider === 'google') return t('Sign up with Google')
    if (provider === 'gitlab') return t('Sign up with GitLab')
    if (provider === 'bitbucket') return t('Sign up with Bitbucket')
    if (provider === 'chatgpt') return t('Sign up with ChatGPT')
    return t('Sign up with GitHub')
  }
  if (provider === 'google') return t('Sign in with Google')
  if (provider === 'gitlab') return t('Sign in with GitLab')
  if (provider === 'bitbucket') return t('Sign in with Bitbucket')
  if (provider === 'chatgpt') return t('Sign in with ChatGPT')
  return t('Sign in with GitHub')
}

interface SignInProps {
  mode?: 'sign-in' | 'sign-up'
  onSubmit: (data: FormValues, options?: SignInSubmitOptions) => void
  onOAuthLogin?: (provider: OAuthLoginMethod) => void
  isLoading?: boolean
  /** Error of the last submit; a breached password is shown on the password field. */
  error?: unknown
  oauthLoading?: OAuthLoginMethod | null
  /** Lets the browser offer passkeys in the email field's autofill; runs on focus to restart the request. */
  onPasskeyAutofill?: () => void
  /** Shows a "Sign in with a passkey" button that opens the browser's passkey prompt. */
  onPasskeySignIn?: () => void
  /** Shows a "Sign in with SSO" button that opens /sso. */
  showSSO?: boolean
  redirect?: string // Optional redirect URL to preserve when switching between sign-in/sign-up
  /** Debug preview routes: cross-links stay on /debug/*-preview; demo user is fill-only. */
  preview?: boolean
}

export function SignIn({
  mode = 'sign-in',
  onSubmit,
  onOAuthLogin,
  isLoading,
  error,
  oauthLoading,
  onPasskeyAutofill,
  onPasskeySignIn,
  redirect,
  preview = false,
  showSSO = false,
}: SignInProps) {
  const t = useT()
  const { isDebugModeOpen } = useDebugMode()
  const { features } = useConsoleProfile()
  const schema =
    mode === 'sign-in' ? createLoginSchema(t) : createSignUpSchema(t)
  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: {
      email: '',
      password: '',
      name: '',
    },
  })
  const [isCreatingDemo, setIsCreatingDemo] = useState(false)

  // A new error object arrives for every refused submit, so the message returns each time.
  useEffect(() => {
    if (!isBreachedPasswordError(error)) return
    form.setError(
      'password',
      {
        message: t(
          "This password was leaked from another website, so it isn't safe to use. Choose a different one.",
        ),
      },
      { shouldFocus: true },
    )
  }, [error, form, t])

  // Watch email value to pass it to recovery page
  const emailValue = form.watch('email')

  const location = useLocation()
  const [lastLoginMethod, setLastLoginMethod] = useState<LoginMethod | null>(
    () => getLastLoginMethod(),
  )
  const [showPassword, setShowPassword] = useState(false)
  const [expandedOAuth, setExpandedOAuth] = useState<OAuthLoginMethod>(() => {
    const last = getLastLoginMethod()
    return isOAuthLoginMethod(last) && last !== 'google' && last !== 'chatgpt'
      ? last
      : DEFAULT_CONSOLE_OAUTH_LOGIN
  })

  // Function to update last login method from storage
  const updateLastLoginMethod = () => {
    setLastLoginMethod(getLastLoginMethod())
  }

  useEffect(() => {
    // Read last login method on mount
    updateLastLoginMethod()

    // Also re-read when page becomes visible (e.g., returning from OAuth)
    const handleVisibilityChange = () => {
      if (document.visibilityState === 'visible') {
        updateLastLoginMethod()
      }
    }

    // Re-read when window gains focus (e.g., returning from OAuth)
    const handleFocus = () => {
      updateLastLoginMethod()
    }

    document.addEventListener('visibilitychange', handleVisibilityChange)
    window.addEventListener('focus', handleFocus)

    return () => {
      document.removeEventListener('visibilitychange', handleVisibilityChange)
      window.removeEventListener('focus', handleFocus)
    }
  }, [])

  // Re-read when location changes (e.g., navigating back to sign-in page)
  useEffect(() => {
    updateLastLoginMethod()
  }, [location.pathname])

  const handleSubmit = (data: z.infer<typeof schema>) => {
    onSubmit(data)
  }

  const formBusy = isLoading || isCreatingDemo
  const showPasskeyButton = mode === 'sign-in' && !!onPasskeySignIn

  const handleCreateDemoUser = async () => {
    if (preview) {
      form.setValue('email', DEMO_USER_EMAIL, {
        shouldDirty: true,
        shouldValidate: true,
      })
      form.setValue('password', DEMO_USER_PASSWORD, {
        shouldDirty: true,
        shouldValidate: true,
      })
      if (mode === 'sign-up') {
        form.setValue('name', DEMO_USER_NAME, {
          shouldDirty: true,
          shouldValidate: true,
        })
      }
      setShowPassword(true)
      toast.message(t('Preview only'), {
        description: t(
          'Demo credentials filled in. Submit does not sign in here.',
        ),
      })
      return
    }

    form.setValue('email', DEMO_USER_EMAIL, {
      shouldDirty: true,
      shouldValidate: true,
    })
    form.setValue('password', DEMO_USER_PASSWORD, {
      shouldDirty: true,
      shouldValidate: true,
    })
    if (mode === 'sign-up') {
      form.setValue('name', DEMO_USER_NAME, {
        shouldDirty: true,
        shouldValidate: true,
      })
    }
    setShowPassword(true)

    toast.message(t('Creating demo user'), {
      description: `${t('Email')}: ${DEMO_USER_EMAIL}. ${t('Password')}: ${DEMO_USER_PASSWORD}`,
    })

    setIsCreatingDemo(true)
    try {
      try {
        await sdk.forConsole.account.create({
          userId: ID.unique(),
          email: DEMO_USER_EMAIL,
          password: DEMO_USER_PASSWORD,
          name: DEMO_USER_NAME,
        })
      } catch (error: unknown) {
        if (!isAccountAlreadyExistsError(error)) {
          toast.error(getErrorMessage(error, t('Failed to create demo user')))
          return
        }
      }

      onSubmit(
        {
          email: DEMO_USER_EMAIL,
          password: DEMO_USER_PASSWORD,
          name: DEMO_USER_NAME,
        },
        { skipAccountCreate: true },
      )
    } finally {
      setIsCreatingDemo(false)
    }
  }

  const showSSOButton = mode === 'sign-in' && showSSO && !preview
  // Side by side when both are offered, so the list of methods stays short.
  const otherMethods =
    showSSOButton || showPasskeyButton ? (
      <div className="flex gap-2">
        {showSSOButton && (
          <div className="min-w-0 flex-1">
            <Button
              asChild
              variant="outline"
              className="h-9 w-full"
              disabled={!!oauthLoading || formBusy}
            >
              <Link
                to="/sso"
                search={{ redirect }}
                aria-label={t('Sign in with SSO')}
              >
                <KeyRound className="size-4" />
                {showPasskeyButton ? t('SSO') : t('Sign in with SSO')}
              </Link>
            </Button>
          </div>
        )}
        {showPasskeyButton && (
          <div className="relative min-w-0 flex-1">
            {lastLoginMethod === 'passkey' && (
              <LastUsedBadge>{t('Last used')}</LastUsedBadge>
            )}
            <Button
              variant="outline"
              type="button"
              className="h-9 w-full"
              aria-label={t('Sign in with a passkey')}
              onClick={onPasskeySignIn}
              disabled={!!oauthLoading || formBusy}
            >
              <Fingerprint className="size-4" />
              {showSSOButton ? t('Passkey') : t('Sign in with a passkey')}
            </Button>
          </div>
        )}
      </div>
    ) : null

  return (
    <AuthFlowIllustrationCard illustration={<AuthFlowIllustrationColumn />}>
      <Form {...form}>
        <form onSubmit={form.handleSubmit(handleSubmit)} className="space-y-6">
          <div className="space-y-2">
            <AuthFlowTitle>
              {mode === 'sign-in' ? t('Welcome back') : t('Create an account')}
            </AuthFlowTitle>
            <AuthFlowDescription>
              {mode === 'sign-in'
                ? t('Sign in to your account')
                : t('Enter your details to create a new account')}
            </AuthFlowDescription>
          </div>

          {onOAuthLogin && (
            <>
              <style>{OAUTH_ACCORDION_STYLES}</style>
              <div className="space-y-4">
                <div className="relative">
                  {mode === 'sign-in' && lastLoginMethod === 'google' && (
                    <LastUsedBadge>{t('Last used')}</LastUsedBadge>
                  )}
                  <Button
                    variant="outline"
                    type="button"
                    data-provider="google"
                    className="h-9 w-full"
                    onClick={() => onOAuthLogin('google')}
                    disabled={!!oauthLoading || formBusy}
                  >
                    <GoogleIcon className="size-4" />
                    {oauthProviderLabel('google', mode, t)}
                  </Button>
                </div>
                {features.accountChatGPT && (
                  <div className="relative">
                    {mode === 'sign-in' && lastLoginMethod === 'chatgpt' && (
                      <LastUsedBadge>{t('Last used')}</LastUsedBadge>
                    )}
                    <Button
                      variant="outline"
                      type="button"
                      data-provider="chatgpt"
                      data-oai-siwc-button
                      className="h-9 w-full"
                      onClick={() => onOAuthLogin('chatgpt')}
                      disabled={!!oauthLoading || formBusy}
                    >
                      <ChatGPTIcon className="size-4" />
                      {oauthProviderLabel('chatgpt', mode, t)}
                    </Button>
                  </div>
                )}
                <div className="oauth-login-row">
                  {VCS_OAUTH_PROVIDERS.map(({ id, Icon }) => {
                    const label = oauthProviderLabel(id, mode, t)
                    const shortLabel = oauthProviderName(id, t)
                    const isLastUsed =
                      mode === 'sign-in' && lastLoginMethod === id
                    const isExpanded = expandedOAuth === id
                    return (
                      <div
                        key={id}
                        className={
                          isExpanded
                            ? 'relative min-w-0 is-expanded'
                            : 'relative min-w-0'
                        }
                        onMouseEnter={() => setExpandedOAuth(id)}
                      >
                        {isLastUsed && (
                          <span data-last-used={id} className="oauth-last-used">
                            <span className="oauth-last-used-dot" />
                            <span className="oauth-last-used-pill">
                              {t('Last used')}
                            </span>
                          </span>
                        )}
                        <Button
                          variant="outline"
                          type="button"
                          data-provider={id}
                          aria-label={
                            isLastUsed ? `${label}. ${t('Last used')}` : label
                          }
                          className="h-9 w-full min-w-0 justify-center gap-0 overflow-hidden px-0 has-[>svg]:px-0"
                          onClick={() => onOAuthLogin(id)}
                          onFocus={() => setExpandedOAuth(id)}
                          disabled={!!oauthLoading || formBusy}
                        >
                          <Icon className="size-4 shrink-0" />
                          <span className="oauth-login-label">
                            <span>
                              <span className="oauth-login-label-text">
                                <span className="oauth-login-label-short">
                                  {shortLabel}
                                </span>
                                <span className="oauth-login-label-full">
                                  {label}
                                </span>
                              </span>
                            </span>
                          </span>
                        </Button>
                      </div>
                    )
                  })}
                </div>
              </div>

              <Divider>
                {otherMethods ? t('Or') : t('Or continue with')}
              </Divider>
            </>
          )}

          {otherMethods && (
            <>
              {otherMethods}

              <Divider>{t('Or continue with')}</Divider>
            </>
          )}

          <div className="space-y-4">
            {mode === 'sign-up' && (
              <FormField
                control={form.control}
                name="name"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>{t('Name')}</FormLabel>
                    <FormControl>
                      <Input placeholder={t('Your name')} {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
            )}

            <FormField
              control={form.control}
              name="email"
              render={({ field }) => (
                <FormItem>
                  <FormLabel>{t('Email')}</FormLabel>
                  <FormControl>
                    <Input
                      type="email"
                      placeholder={t('Your email')}
                      autoComplete={
                        mode === 'sign-in' && onPasskeyAutofill
                          ? 'username webauthn'
                          : undefined
                      }
                      onFocus={
                        mode === 'sign-in' ? onPasskeyAutofill : undefined
                      }
                      {...field}
                    />
                  </FormControl>
                  <FormMessage />
                </FormItem>
              )}
            />

            <FormField
              control={form.control}
              name="password"
              render={({ field }) => (
                <FormItem>
                  <FormLabel>{t('Password')}</FormLabel>
                  <div className="relative">
                    <FormControl>
                      <Input
                        type={showPassword ? 'text' : 'password'}
                        placeholder={t('Your password')}
                        autoComplete={
                          mode === 'sign-up'
                            ? 'new-password'
                            : 'current-password'
                        }
                        className="pe-10"
                        {...field}
                      />
                    </FormControl>
                    <button
                      type="button"
                      onClick={() => setShowPassword((current) => !current)}
                      className="absolute end-2 top-1/2 -translate-y-1/2 rounded-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                      aria-label={
                        showPassword ? t('Hide password') : t('Show password')
                      }
                    >
                      {showPassword ? (
                        <EyeOff className="h-4 w-4" />
                      ) : (
                        <Eye className="h-4 w-4" />
                      )}
                    </button>
                  </div>
                  <FormMessage />
                  {mode === 'sign-in' && (
                    <Link
                      to={preview ? '/debug/recovery-preview' : '/recovery'}
                      search={emailValue ? { email: emailValue } : undefined}
                      className="link-neutral text-sm"
                    >
                      {t('Forgot your password?')}
                    </Link>
                  )}
                </FormItem>
              )}
            />
          </div>

          <div className="relative">
            {mode === 'sign-in' &&
              (lastLoginMethod === 'email' ||
                (lastLoginMethod === 'passkey' && !showPasskeyButton)) && (
                <LastUsedBadge>{t('Last used')}</LastUsedBadge>
              )}
            <Button
              type="submit"
              variant="brandCta"
              className="w-full"
              disabled={formBusy}
            >
              {mode === 'sign-in' ? t('Sign in') : t('Sign up')}
            </Button>
          </div>

          <AuthFlowDescription className="text-center">
            {mode === 'sign-in'
              ? t("Don't have an account?")
              : t('Already have an account?')}{' '}
            <Link
              to={
                preview
                  ? mode === 'sign-in'
                    ? '/debug/sign-up-preview'
                    : '/debug/sign-in-preview'
                  : mode === 'sign-in'
                    ? '/sign-up'
                    : '/sign-in'
              }
              search={!preview && redirect ? { redirect } : undefined}
              className="link-neutral"
            >
              {mode === 'sign-in' ? t('Sign up') : t('Sign in')}
            </Link>
          </AuthFlowDescription>
        </form>
      </Form>
      {isDebugModeOpen ? (
        <div
          dir="ltr"
          lang="en"
          data-analytics-track="false"
          className="mt-6 rounded-lg border border-[color-mix(in_srgb,var(--network-globe-edge)_20%,var(--border))] bg-muted/40 p-3 text-left"
        >
          <p className="flex items-center gap-1.5 text-[10px] font-medium uppercase tracking-wider text-[var(--network-globe-edge)]/75">
            <Bug className="h-3 w-3 shrink-0 text-[var(--network-globe-edge)]" />
            Debug
          </p>
          <p className="mt-1 text-[11px] leading-relaxed text-[var(--network-globe-edge)]/80">
            Create a demo user and sign in with these credentials.
          </p>
          <dl className="mt-2 space-y-1 font-mono text-[11px]">
            <div className="flex gap-2">
              <dt className="shrink-0 text-[var(--network-globe-edge)]/70">
                Email
              </dt>
              <dd className="min-w-0 break-all text-foreground">
                {DEMO_USER_EMAIL}
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="shrink-0 text-[var(--network-globe-edge)]/70">
                Password
              </dt>
              <dd className="min-w-0 break-all text-foreground">
                {DEMO_USER_PASSWORD}
              </dd>
            </div>
          </dl>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="mt-3 h-7 border-[color-mix(in_srgb,var(--network-globe-edge)_30%,var(--border))] bg-transparent text-[12px] text-foreground hover:bg-[color-mix(in_srgb,var(--network-globe-edge)_12%,transparent)] hover:text-foreground"
            disabled={formBusy}
            onClick={() => {
              void handleCreateDemoUser()
            }}
          >
            Create demo user
          </Button>
        </div>
      ) : null}
    </AuthFlowIllustrationCard>
  )
}

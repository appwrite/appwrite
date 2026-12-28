'use client'

import { useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import * as z from 'zod'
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
import { performConsoleSignOut } from '@/lib/react-query/hooks/auth'
import { useT, type Translator } from '@/lib/i18n/translate'

const createChangeEmailSchema = (t: Translator) =>
  z.object({
    email: z.string().email(t('Please enter a valid email address')),
    password: z.string().min(1, t('Password is required')),
  })

const createAddEmailSchema = (t: Translator) =>
  z.object({
    email: z.string().email(t('Please enter a valid email address')),
    password: z.string().min(8, t('Password must be at least 8 characters')),
  })

type ChangeEmailValues = z.infer<ReturnType<typeof createChangeEmailSchema>>

interface VerifyEmailProps {
  onResend?: () => void
  /** Moves the account to another address; rejects when the update fails, keeping the form open. */
  onChangeEmail?: (values: ChangeEmailValues) => Promise<unknown>
  /**
   * The account has no address, as after an OAuth2 sign-in that withheld it.
   * It has no password either, so the form sets a first one.
   */
  isEmailMissing?: boolean
  isResendLoading?: boolean
  /** Seconds until another email may be sent; the resend button waits until it reaches 0. */
  resendCooldown?: number
  /** Optional redirect path to preserve when linking to sign-in (e.g. / or /projects/xyz) */
  redirect?: string
  /** When 'confirming', only show the verifying message (same card layout as sign-in) */
  status?: 'pending' | 'confirming'
  /** Debug preview: render actions without navigating (avoids /sign-out preload side effects). */
  preview?: boolean
}

export function VerifyEmail({
  onResend,
  onChangeEmail,
  isEmailMissing = false,
  isResendLoading,
  resendCooldown = 0,
  redirect,
  status = 'pending',
  preview = false,
}: VerifyEmailProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const [isSigningOutToSignIn, setIsSigningOutToSignIn] = useState(false)
  const [isChangingEmail, setIsChangingEmail] = useState(false)
  const form = useForm<ChangeEmailValues>({
    resolver: zodResolver(
      isEmailMissing ? createAddEmailSchema(t) : createChangeEmailSchema(t),
    ),
    defaultValues: { email: '', password: '' },
  })

  // Session is still active on this page, so /sign-in would bounce back here.
  // Sign out first, then open sign-in (optionally preserving a pending redirect).
  const handleSignIn = () => {
    if (preview || isSigningOutToSignIn) return
    setIsSigningOutToSignIn(true)
    void performConsoleSignOut(queryClient, {
      redirect: redirect || undefined,
    })
  }

  const handleChangeEmail = async (values: ChangeEmailValues) => {
    if (!onChangeEmail) return
    try {
      await onChangeEmail(values)
      form.reset()
      setIsChangingEmail(false)
    } catch {
      // The caller reports the failure; keep the form for another try.
    }
  }

  // Impersonators cannot write to the account, so there is no form to show them.
  const isEditingEmail = isChangingEmail || (isEmailMissing && !!onChangeEmail)

  if (isEditingEmail && status === 'pending') {
    return (
      <AuthFlowIllustrationCard illustration={<AuthFlowIllustrationColumn />}>
        <Form {...form}>
          <form
            onSubmit={form.handleSubmit(handleChangeEmail)}
            className="space-y-6"
          >
            <div className="space-y-2">
              <AuthFlowTitle>
                {isEmailMissing ? t('Add your email') : t('Change your email')}
              </AuthFlowTitle>
              <AuthFlowDescription>
                {isEmailMissing
                  ? t(
                      'Your account has no email address yet. Enter one and choose a password. We will send a verification link there.',
                    )
                  : t(
                      'Enter the right address and your password. We will send a new verification link there.',
                    )}
              </AuthFlowDescription>
            </div>
            <div className="space-y-4">
              <FormField
                control={form.control}
                name="email"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>{t('Email')}</FormLabel>
                    <FormControl>
                      <Input type="email" autoComplete="email" {...field} />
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
                    <FormControl>
                      <Input
                        type="password"
                        autoComplete={
                          isEmailMissing ? 'new-password' : 'current-password'
                        }
                        {...field}
                      />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
            </div>
            <div className="space-y-4">
              <Button
                type="submit"
                variant="brandCta"
                className="w-full"
                disabled={form.formState.isSubmitting}
              >
                {isEmailMissing ? t('Add email') : t('Update email')}
              </Button>
              {isEmailMissing ? (
                <Button
                  type="button"
                  variant="ghost"
                  className="w-full"
                  disabled={form.formState.isSubmitting || isSigningOutToSignIn}
                  onClick={handleSignIn}
                >
                  {t('Sign out')}
                </Button>
              ) : (
                <Button
                  type="button"
                  variant="ghost"
                  className="w-full"
                  disabled={form.formState.isSubmitting}
                  onClick={() => {
                    form.reset()
                    setIsChangingEmail(false)
                  }}
                >
                  {t('Cancel')}
                </Button>
              )}
            </div>
          </form>
        </Form>
      </AuthFlowIllustrationCard>
    )
  }

  return (
    <AuthFlowIllustrationCard illustration={<AuthFlowIllustrationColumn />}>
      <div className="space-y-6">
        <div className="space-y-2">
          <AuthFlowTitle>
            {status === 'confirming'
              ? t('Verifying your email')
              : t('Verify your email')}
          </AuthFlowTitle>
          <AuthFlowDescription>
            {status === 'confirming'
              ? t('Please wait while we confirm your email address.')
              : isEmailMissing
                ? t('This account has no email address yet.')
                : t(
                    "We've sent a verification link to your email address. Click the link to verify your account and access the console.",
                  )}
          </AuthFlowDescription>
        </div>
        {status === 'pending' && (
          <>
            <div className="space-y-4">
              {onResend && (
                <Button
                  variant="brandCta"
                  className="w-full"
                  onClick={onResend}
                  disabled={
                    isResendLoading ||
                    isSigningOutToSignIn ||
                    resendCooldown > 0
                  }
                >
                  {resendCooldown > 0
                    ? t('Resend email in {seconds}s').replace(
                        '{seconds}',
                        String(resendCooldown),
                      )
                    : t('Resend verification email')}
                </Button>
              )}
              {preview ? (
                <Button
                  type="button"
                  variant={onResend ? 'ghost' : 'brandCta'}
                  className="w-full"
                >
                  {t('Sign out')}
                </Button>
              ) : (
                <Link to="/sign-out" className="block" preload={false}>
                  <Button
                    variant={onResend ? 'ghost' : 'brandCta'}
                    className="w-full"
                    disabled={isSigningOutToSignIn}
                  >
                    {t('Sign out')}
                  </Button>
                </Link>
              )}
            </div>
            <div className="space-y-1">
              <AuthFlowDescription className="text-center">
                {t('Already verified?')}{' '}
                {preview ? (
                  <span className="link-neutral">{t('Sign in')}</span>
                ) : (
                  <button
                    type="button"
                    className="link-neutral disabled:opacity-50"
                    onClick={handleSignIn}
                    disabled={isSigningOutToSignIn}
                  >
                    {t('Sign in')}
                  </button>
                )}
              </AuthFlowDescription>
              {onChangeEmail && (
                <AuthFlowDescription className="text-center">
                  {t('Wrong email?')}{' '}
                  <button
                    type="button"
                    className="link-neutral disabled:opacity-50"
                    onClick={() => setIsChangingEmail(true)}
                    disabled={isSigningOutToSignIn}
                  >
                    {t('Change email')}
                  </button>
                </AuthFlowDescription>
              )}
            </div>
          </>
        )}
      </div>
    </AuthFlowIllustrationCard>
  )
}

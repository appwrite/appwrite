/**
 * Stripe utility functions
 *
 * Handles Stripe.js initialization and theme configuration
 */

// The pure entry loads Stripe.js when billing first asks for it; the default
// entry injects it on import, which put it on every page.
import type { Appearance, Stripe } from '@stripe/stripe-js'
import { loadStripe } from '@stripe/stripe-js/pure'
import { getRuntimeConfig } from '@/lib/runtime-config'

let stripePromise: Promise<Stripe | null> | null = null

/**
 * A payment failure that keeps a stable cause (Stripe's decline or error code,
 * or our own for states Stripe reports without one) next to the message the
 * user sees, so analytics can count failures by cause without the message.
 */
export class StripePaymentError extends Error {
  readonly code: string

  constructor(message: string, code: string) {
    super(message)
    this.name = 'StripePaymentError'
    this.code = code
  }
}

/** The most specific cause Stripe gives: decline code, then error code, then type. */
export function getStripeErrorCode(error: {
  decline_code?: string | null
  code?: string | null
  type?: string | null
}): string {
  return error.decline_code || error.code || error.type || 'unknown'
}

/**
 * Get or create Stripe instance
 *
 * @param publishableKey - Stripe publishable key
 * @returns Stripe instance promise
 */
export function getStripeInstance(
  publishableKey?: string,
): Promise<Stripe | null> {
  if (!publishableKey) {
    return Promise.resolve(null)
  }

  if (!stripePromise) {
    stripePromise = loadStripe(publishableKey)
  }

  return stripePromise
}

/**
 * Get Stripe appearance configuration based on theme
 *
 * @param theme - Current theme ('light' | 'dark')
 * @returns Stripe appearance configuration
 */
export function getStripeAppearance(theme: string | undefined): {
  theme: 'stripe' | 'night' | 'flat'
  variables?: {
    colorPrimary?: string
    colorBackground?: string
    colorText?: string
    colorDanger?: string
    fontFamily?: string
    spacingUnit?: string
    borderRadius?: string
  }
} {
  const isDark = !theme || theme === 'dark' || theme === 'system'

  if (isDark) {
    return {
      theme: 'night',
      variables: {
        colorPrimary: '#3b82f6',
        colorBackground: '#0a0a0a',
        colorText: '#ffffff',
        colorDanger: '#ef4444',
        fontFamily: 'system-ui, sans-serif',
        spacingUnit: '4px',
        borderRadius: '8px',
      },
    }
  }

  return {
    theme: 'stripe',
    variables: {
      colorPrimary: '#3b82f6',
      colorBackground: '#ffffff',
      colorText: '#0a0a0a',
      colorDanger: '#ef4444',
      fontFamily: 'system-ui, sans-serif',
      spacingUnit: '4px',
      borderRadius: '8px',
    },
  }
}

/**
 * Get Stripe appearance based on current theme
 *
 * @param theme - Current theme from useTheme hook
 * @returns Stripe appearance configuration
 */
export function getStripeAppearanceFromTheme(theme: string | undefined) {
  return getStripeAppearance(theme)
}

/**
 * The Payment Element dressed as the Console's own inputs (36px high, 14px
 * text, 13px labels), for a card form that sits among other Console fields.
 * Stripe renders in an iframe and cannot read our CSS variables, so the
 * colours repeat the theme's card, input and ring tokens.
 */
export function getStripeEmbeddedAppearance(
  theme: string | undefined,
): Appearance {
  const isDark = !theme || theme === 'dark' || theme === 'system'
  const colors = isDark
    ? {
        background: '#222226',
        text: '#fafafa',
        muted: '#9f9fa9',
        border: '#2d2d31',
        ring: '#52525c',
        danger: '#f87171',
      }
    : {
        background: '#ffffff',
        text: '#09090b',
        muted: '#71717b',
        border: '#e4e4e7',
        ring: '#d4d4d8',
        danger: '#dc2626',
      }

  return {
    theme: isDark ? 'night' : 'stripe',
    labels: 'above',
    variables: {
      colorPrimary: colors.text,
      colorBackground: colors.background,
      colorText: colors.text,
      colorTextSecondary: colors.muted,
      colorTextPlaceholder: colors.muted,
      colorDanger: colors.danger,
      fontFamily:
        '-apple-system, system-ui, "Segoe UI", Roboto, Helvetica, Arial, sans-serif',
      fontSizeBase: '14px',
      spacingUnit: '4px',
      gridRowSpacing: '16px',
      gridColumnSpacing: '12px',
      borderRadius: '8px',
    },
    rules: {
      '.Label': {
        fontSize: '13px',
        fontWeight: '500',
        color: colors.text,
        marginBottom: '8px',
      },
      '.Input': {
        padding: '8px 12px',
        fontSize: '14px',
        lineHeight: '18px',
        border: `1px solid ${colors.border}`,
        boxShadow: 'none',
      },
      '.Input:focus': {
        borderColor: colors.ring,
        boxShadow: `0 0 0 3px ${colors.ring}80`,
      },
      '.Input--invalid': {
        borderColor: colors.danger,
        boxShadow: 'none',
      },
      '.Error': { fontSize: '12px' },
      '.TermsText': { fontSize: '12px', color: colors.muted },
    },
  }
}

/**
 * Drive a PaymentIntent that needs customer action to completion.
 *
 * The backend may return a clientSecret with the PI in
 * `requires_payment_method` (no PM attached yet), `requires_confirmation`
 * (server didn't pre-confirm), or `requires_action` (server confirmed, needs
 * 3DS). `stripe.confirmCardPayment` handles all three - it attaches the
 * payment method if provided, confirms the PI, and runs the 3DS challenge
 * inline. If the PI is already settled we do nothing.
 *
 * Pass `paymentMethod` (Stripe `pm_...` id) to attach/re-attach the card
 * when the PI has no PM bound to it (e.g. on retry after a previous
 * authentication failure).
 */
export async function confirmPayment(config: {
  clientSecret: string
  paymentMethod?: string
  publishableKey?: string
}): Promise<void> {
  const envKey = getRuntimeConfig().stripePublishableKey || undefined
  const stripe = await getStripeInstance(
    config.publishableKey ??
      (typeof window !== 'undefined'
        ? ((window as Window & { __STRIPE_PUBLISHABLE_KEY__?: string })
            .__STRIPE_PUBLISHABLE_KEY__ ?? envKey)
        : envKey),
  )
  if (!stripe) {
    throw new StripePaymentError('Stripe not available', 'stripe_unavailable')
  }

  const { paymentIntent, error: retrieveError } =
    await stripe.retrievePaymentIntent(config.clientSecret)
  if (retrieveError) {
    throw new StripePaymentError(
      retrieveError.message ?? 'Failed to retrieve payment status',
      getStripeErrorCode(retrieveError),
    )
  }

  const status = paymentIntent?.status
  if (
    status === 'succeeded' ||
    status === 'processing' ||
    status === 'requires_capture'
  ) {
    return
  }

  if (
    status === 'requires_payment_method' ||
    status === 'requires_confirmation' ||
    status === 'requires_action'
  ) {
    if (status === 'requires_payment_method' && !config.paymentMethod) {
      throw new StripePaymentError(
        'The card must be re-entered to complete this payment. Please try again with a different payment method.',
        'card_reentry_required',
      )
    }
    const confirmData = config.paymentMethod
      ? { payment_method: config.paymentMethod }
      : undefined
    const { error, paymentIntent: updatedIntent } =
      await stripe.confirmCardPayment(config.clientSecret, confirmData)
    if (error) {
      throw new StripePaymentError(
        error.message ?? 'Payment confirmation failed',
        getStripeErrorCode(error),
      )
    }

    // If the user dismissed the 3DS modal the PI reverts to
    // requires_payment_method without surfacing an error in `error` - detect
    // this and throw an actionable message.
    if (updatedIntent?.status === 'requires_payment_method') {
      throw new StripePaymentError(
        'Authentication was cancelled. Please try again or use a different payment method.',
        'authentication_cancelled',
      )
    }
    if (
      updatedIntent &&
      updatedIntent.status !== 'succeeded' &&
      updatedIntent.status !== 'processing' &&
      updatedIntent.status !== 'requires_capture'
    ) {
      throw new StripePaymentError(
        `Payment did not complete (status: ${updatedIntent.status}).`,
        `payment_${updatedIntent.status}`,
      )
    }
    return
  }

  throw new StripePaymentError(
    `Payment cannot be completed in its current state (${status ?? 'unknown'}).`,
    `payment_${status ?? 'unknown'}`,
  )
}

/**
 * Confirm a SetupIntent for a card already saved on the customer.
 *
 * Used to register a mandate on an Indian card: the bank asks for an OTP once
 * here, so later automatic payments under the mandate limit go through
 * without one.
 */
export async function confirmSetup(config: {
  clientSecret: string
  paymentMethod: string
}): Promise<void> {
  const envKey = getRuntimeConfig().stripePublishableKey || undefined
  const stripe = await getStripeInstance(
    typeof window !== 'undefined'
      ? ((window as Window & { __STRIPE_PUBLISHABLE_KEY__?: string })
          .__STRIPE_PUBLISHABLE_KEY__ ?? envKey)
      : envKey,
  )
  if (!stripe) throw new Error('Stripe not available')

  const { error, setupIntent } = await stripe.confirmCardSetup(
    config.clientSecret,
    { payment_method: config.paymentMethod },
  )
  if (error) throw new Error(error.message ?? 'Authentication failed')

  if (setupIntent?.status === 'requires_payment_method') {
    throw new Error('Authentication was cancelled. Please try again.')
  }
  if (setupIntent?.status !== 'succeeded') {
    throw new Error(
      `Setup did not complete (status: ${setupIntent?.status ?? 'unknown'}).`,
    )
  }
}

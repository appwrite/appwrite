/**
 * A payment failure that keeps a stable cause (Stripe's decline or error code,
 * or our own for states Stripe reports without one) next to the message the
 * user sees, so analytics can count failures by cause without the message.
 *
 * Kept separate from `stripe.ts` so analytics modules can inspect error types
 * without pulling `@stripe/stripe-js` into the root bundle.
 */
export class StripePaymentError extends Error {
  readonly code: string

  constructor(message: string, code: string) {
    super(message)
    this.name = 'StripePaymentError'
    this.code = code
  }
}

import { createFileRoute, redirect } from '@tanstack/react-router'

// Billing addresses come from each card's Stripe address now; Cloud keeps its
// own copies internal, so the old page only redirects.
export const Route = createFileRoute('/_public/account/billing-addresses')({
  beforeLoad: () => {
    throw redirect({ to: '/account/payment-methods', replace: true })
  },
})

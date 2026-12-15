/**
 * A card's Stripe billing address, which Cloud copies onto every organization
 * the card is primary for. `PATCH /v1/account/payment-methods/:id/billing-address`
 * and `billingAddress` on the payment method are new in Cloud and in no
 * generated SDK yet; switch to `account.updatePaymentMethodBillingAddress`
 * once the SDK carries it.
 */

import type { Client, Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export type CardBillingAddress = Pick<
  Models.BillingAddress,
  'country' | 'streetAddress' | 'addressLine2' | 'city' | 'state' | 'postalCode'
>

/**
 * The card's address as Stripe has it: null when the card has none, undefined
 * when the server does not report it. Only the single GET reads Stripe; the
 * list always returns null, so never read it from there.
 */
export async function fetchCardBillingAddress(
  paymentMethodId: string,
): Promise<CardBillingAddress | null | undefined> {
  const method = await sdk.forConsole.account.getPaymentMethod({
    paymentMethodId,
  })
  return (method as { billingAddress?: CardBillingAddress | null })
    .billingAddress
}

export function updateCardBillingAddress(
  client: Client,
  {
    paymentMethodId,
    ...address
  }: CardBillingAddress & { paymentMethodId: string },
): Promise<Models.PaymentMethod> {
  return client.call(
    'patch',
    new URL(
      `${client.config.endpoint}/account/payment-methods/${encodeURIComponent(paymentMethodId)}/billing-address`,
    ),
    {
      'X-Appwrite-Project': client.config.project,
      'content-type': 'application/json',
    },
    address,
  ) as Promise<Models.PaymentMethod>
}

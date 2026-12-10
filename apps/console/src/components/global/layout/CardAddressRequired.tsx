import { useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { UpdateCardAddress } from '@/components/pages/organizations/$orgId/billing/UpdateCardAddress'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { fetchCardBillingAddress } from '@/lib/appwrite/card-billing-address'
import { canManageOrgBilling } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  useBillingPlans,
  useOrganizationById,
  useOrganizationScopes,
  usePaymentMethods,
} from '@/lib/react-query/hooks'

/**
 * Blocks a paid organization whose primary card has no billing address until
 * its owner adds one, if they manage billing: the address endpoint is
 * account-scoped, so nobody else can. Cloud copies that address onto the
 * organization as `billingAddressId`. With `checkCard`, the card itself is
 * read from Stripe too: switching to a card without one keeps the old id.
 */
export function CardAddressRequired({
  orgId,
  checkCard = false,
}: {
  orgId?: string | null
  checkCard?: boolean
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const { features } = useConsoleProfile()
  const { organization } = useOrganizationById(
    features.billing ? orgId : undefined,
  )
  const { plans } = useBillingPlans()
  const { access } = useOrganizationScopes(orgId, undefined, {
    projectId: null,
  })
  const [savedId, setSavedId] = useState<string | null>(null)

  const paymentMethodId = organization?.paymentMethodId
  const eligible =
    !!paymentMethodId &&
    (plans[organization?.billingPlan ?? '']?.price ?? 0) > 0 &&
    canManageOrgBilling(access, features)
  const { paymentMethods } = usePaymentMethods({ enabled: eligible })
  const owned = paymentMethods.some((pm) => pm.$id === paymentMethodId)
  const { data: cardAddress } = useQuery({
    queryKey: ['payment-method', paymentMethodId, 'billing-address'],
    queryFn: () => fetchCardBillingAddress(paymentMethodId!),
    enabled: checkCard && eligible && owned && !!organization?.billingAddressId,
    retry: false,
  })

  if (
    !organization ||
    !paymentMethodId ||
    !eligible ||
    !owned ||
    savedId === paymentMethodId ||
    (organization.billingAddressId && cardAddress !== null)
  ) {
    return null
  }

  return (
    <UpdateCardAddress
      open
      blocking
      paymentMethodId={paymentMethodId}
      onSuccess={() => {
        setSavedId(paymentMethodId)
        toast.success(t('Billing address saved'))
        void queryClient.invalidateQueries({
          queryKey: ['organization', organization.$id],
        })
      }}
    />
  )
}

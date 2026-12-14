import { useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { MapPin } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { FullScreenCurtain } from '@/components/global/shared/FullScreenCurtain'
import {
  CardAddressFields,
  useCardAddressForm,
} from '@/components/pages/organizations/$orgId/billing/UpdateCardAddress'
import { BusinessPurchase } from '@/components/pages/upgrade/BusinessPurchase'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { fetchCardBillingAddress } from '@/lib/appwrite/card-billing-address'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'
import { canManageOrgBilling } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  localeQueryOptions,
  useBillingPlans,
  useOrganizationById,
  useOrganizationScopes,
  usePaymentMethods,
  useUpdateOrganizationTaxId,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/**
 * Blocks a paid organization whose primary card has no billing address until
 * its owner adds one, if they manage billing: the address endpoint is
 * account-scoped, so nobody else can. Indian cards only, for now. Cloud copies that address onto the
 * organization as `billingAddressId`. With `checkCard`, the card itself is
 * read from Stripe too: switching to a card without one keeps the old id.
 */
export function BillingAddressCurtain({
  orgId,
  checkCard = false,
}: {
  orgId?: string | null
  checkCard?: boolean
}) {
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
  const card = paymentMethods.find((pm) => pm.$id === paymentMethodId)
  // Cache-only: an empty card country falls back to a locale already fetched.
  const { data: locale } = useQuery({ ...localeQueryOptions(), enabled: false })
  const india = !!card && (card.country || locale?.countryCode) === 'IN'
  const { data: cardAddress } = useQuery({
    queryKey: ['payment-method', paymentMethodId, 'billing-address'],
    queryFn: () => fetchCardBillingAddress(paymentMethodId!),
    enabled: checkCard && eligible && india && !!organization?.billingAddressId,
    retry: false,
  })

  if (
    !organization ||
    !paymentMethodId ||
    !eligible ||
    !india ||
    savedId === paymentMethodId ||
    (organization.billingAddressId && cardAddress !== null)
  ) {
    return null
  }

  return (
    <BillingAddressForm
      orgId={organization.$id}
      paymentMethodId={paymentMethodId}
      onSaved={() => setSavedId(paymentMethodId)}
    />
  )
}

function BillingAddressForm({
  orgId,
  paymentMethodId,
  onSaved,
}: {
  orgId: string
  paymentMethodId: string
  onSaved: () => void
}) {
  const t = useT()
  const queryClient = useQueryClient()
  // Only Indian cards reach this; Stripe would preselect the locale's country.
  const form = useCardAddressForm('IN')
  const updateTaxId = useUpdateOrganizationTaxId()
  const [business, setBusiness] = useState(false)
  const [taxId, setTaxId] = useState('')
  const [saving, setSaving] = useState(false)

  const gstin = form.country === 'IN'
  const businessTaxId = gstin && business ? taxId.toUpperCase().trim() : ''
  const ready =
    !form.loading &&
    !form.postalCodeTooLong &&
    (!(gstin && business) || GSTIN_PATTERN.test(businessTaxId))

  // Without Stripe nothing can be saved, so never lock the organization behind it.
  if (form.unavailable) return null

  const save = async () => {
    setSaving(true)
    try {
      if (!(await form.save(paymentMethodId))) return
      if (businessTaxId) {
        await updateTaxId.mutateAsync({
          organizationId: orgId,
          billingTaxId: businessTaxId,
        })
      }
      onSaved()
      toast.success(t('Billing address saved'))
      void queryClient.invalidateQueries({ queryKey: ['organization', orgId] })
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to save billing address')))
    } finally {
      setSaving(false)
    }
  }

  return (
    <FullScreenCurtain
      role="dialog"
      icon={MapPin}
      title={t('Add your billing address')}
      description={t(
        'To comply with Indian government tax regulations, we are required to collect a valid billing address and a Goods and Services Tax Identification Number (GSTIN) from GST-registered businesses. Please provide accurate and up-to-date information to ensure correct tax calculation and invoicing.',
      )}
      actions={
        <Button variant="brandCta" disabled={!ready || saving} onClick={save}>
          {t('Save')}
        </Button>
      }
    >
      <div className="mt-8 w-full space-y-6 text-start">
        <div>
          <CardAddressFields form={form} />
        </div>
        {gstin ? (
          <BusinessPurchase
            enabled={business}
            onEnabledChange={setBusiness}
            taxId={taxId.toUpperCase()}
            onTaxIdChange={setTaxId}
            gstin
            disabled={saving}
          />
        ) : null}
      </div>
    </FullScreenCurtain>
  )
}

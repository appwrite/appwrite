import { useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { Receipt } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { FullScreenCurtain } from '@/components/global/shared/FullScreenCurtain'
import { BillingAddress } from '@/components/pages/upgrade/BillingAddress'
import { BusinessPurchase } from '@/components/pages/upgrade/BusinessPurchase'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useVisitorCountryCode } from '@/hooks/use-visitor-country'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { GSTIN_PATTERN, needsGstBillingDetails } from '@/lib/billing/gstin'
import { useT } from '@/lib/i18n/translate'
import {
  canSeeOrganizationBilling,
  useBillingAddress,
  useBillingAddresses,
  useOrganizationById,
  useOrganizationScopes,
  useSetOrganizationBillingAddress,
  useUpdateOrganizationTaxId,
} from '@/lib/react-query/hooks'

/**
 * GST invoices for Indian paid organizations need a billing address with a
 * state, and a registered business's GSTIN. Nothing dismisses this curtain:
 * saving the details does.
 */
export function IndiaBillingCurtain({ orgId }: { orgId?: string | null }) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { organization } = useOrganizationById(
    features.billing ? orgId : undefined,
  )
  const paid =
    !!organization &&
    organization.plan !== 'free' &&
    organization.plan !== 'education'
  const { address, isLoading: addressLoading } = useBillingAddress(
    paid ? organization.billingAddressId : undefined,
    orgId ?? undefined,
  )
  const visitorCountry = useVisitorCountryCode()
  const { access, isLoading: scopesLoading } = useOrganizationScopes(
    paid ? orgId : undefined,
    undefined,
    { projectId: null },
  )
  const due =
    paid &&
    !addressLoading &&
    needsGstBillingDetails({
      billingAddressId: organization.billingAddressId,
      address,
      visitorCountry,
    })
  // Stays up until saved: adding the missing state through "Edit address"
  // must not drop the curtain before the GSTIN is in.
  const [shownFor, setShownFor] = useState<string | null>(null)
  if (due && orgId && shownFor !== orgId) setShownFor(orgId)

  if (!orgId || shownFor !== orgId || scopesLoading) return null

  if (!canSeeOrganizationBilling(access)) {
    return (
      <FullScreenCurtain
        role="dialog"
        icon={Receipt}
        title={t('Billing details required')}
        description={t(
          'GST invoices for this organization need a billing address. Ask an organization owner or billing manager to add it.',
        )}
      />
    )
  }

  return (
    <IndiaBillingForm
      orgId={orgId}
      billingAddressId={organization?.billingAddressId}
      onSaved={() => setShownFor(null)}
    />
  )
}

function IndiaBillingForm({
  orgId,
  billingAddressId,
  onSaved,
}: {
  orgId: string
  billingAddressId: string | null | undefined
  onSaved: () => void
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const { addresses } = useBillingAddresses()
  const setAddress = useSetOrganizationBillingAddress()
  const updateTaxId = useUpdateOrganizationTaxId()
  const [pickedAddressId, setPickedAddressId] = useState<string | null>(null)
  const [business, setBusiness] = useState(false)
  const [taxId, setTaxId] = useState('')
  const [saving, setSaving] = useState(false)

  const selected =
    addresses.find((address) => address.$id === pickedAddressId) ??
    addresses.find((address) => address.$id === billingAddressId) ??
    addresses[0]
  const gstin = selected?.country === 'IN'
  const taxIdValue = gstin ? taxId.toUpperCase() : taxId
  const ready =
    !!selected &&
    (!gstin || !!selected.state) &&
    (!business ||
      (gstin ? GSTIN_PATTERN.test(taxIdValue.trim()) : !!taxIdValue.trim()))

  async function save() {
    if (!selected || !ready) return
    setSaving(true)
    try {
      // The tax ID goes first: the address alone clears the curtain.
      if (business) {
        await updateTaxId.mutateAsync({
          organizationId: orgId,
          billingTaxId: taxIdValue.trim(),
        })
      }
      await setAddress.mutateAsync({
        organizationId: orgId,
        billingAddressId: selected.$id,
      })
      await Promise.all([
        queryClient.refetchQueries({ queryKey: ['organization', orgId] }),
        queryClient.refetchQueries({
          queryKey: ['billing-address', selected.$id],
        }),
      ])
      toast.success(t('Billing details saved'))
      onSaved()
    } catch (error) {
      toast.error(
        error instanceof Error
          ? error.message
          : t('Failed to save billing details'),
      )
    } finally {
      setSaving(false)
    }
  }

  return (
    <FullScreenCurtain
      role="dialog"
      icon={Receipt}
      title={t('Billing details required')}
      description={t(
        'GST invoices need a billing address with a state. If you are a registered business, add your GSTIN too.',
      )}
      actions={
        <Button
          variant="brandCta"
          disabled={!ready || saving}
          onClick={save}
          {...analyticsAttrs('india-billing-save')}
        >
          {t('Save')}
        </Button>
      }
    >
      <div className="mt-8 w-full space-y-6 text-start">
        <BillingAddress
          addresses={addresses}
          selectedId={selected?.$id}
          onSelect={setPickedAddressId}
          disabled={saving}
        />
        <BusinessPurchase
          enabled={business}
          onEnabledChange={setBusiness}
          taxId={taxIdValue}
          onTaxIdChange={setTaxId}
          gstin={gstin}
          disabled={saving}
        />
      </div>
    </FullScreenCurtain>
  )
}

import { useEffect, useRef, useState } from 'react'
import type {
  StripeAddressElement,
  StripeAddressElementChangeEvent,
  StripeElements,
} from '@stripe/stripe-js'
import { useTheme } from 'next-themes'
import { Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  warningAlertContainerClassName,
  warningAlertTextClassName,
} from '@/components/global/shared/WarningAlert'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { sdk } from '@/lib/appwrite/sdk'
import { updateCardBillingAddress } from '@/lib/appwrite/card-billing-address'
import { getRuntimeConfig } from '@/lib/runtime-config'
import {
  getStripeAppearanceFromTheme,
  getStripeInstance,
} from '@/lib/utils/stripe'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/**
 * Stripe's Address Element in billing mode, saved onto a card. `save` resolves
 * false when Stripe's own validation stops it. `defaultCountry` preselects the
 * element's country and stands in for it until the element reports one.
 */
export function useCardAddressForm(defaultCountry = '') {
  const { theme } = useTheme()
  // State, not a ref: a dialog portal attaches the node after this effect first runs.
  const [container, setContainer] = useState<HTMLDivElement | null>(null)
  const elementsRef = useRef<StripeElements | null>(null)
  const addressElementRef = useRef<StripeAddressElement | null>(null)
  const [loading, setLoading] = useState(true)
  const [unavailable, setUnavailable] = useState(false)
  const [value, setValue] = useState<
    StripeAddressElementChangeEvent['value'] | null
  >(null)

  useEffect(() => {
    if (!container) return
    let mounted = true
    let element: StripeAddressElement | null = null
    setLoading(true)

    void (async () => {
      const stripe = await getStripeInstance(
        getRuntimeConfig().stripePublishableKey ||
          (window as Window & { __STRIPE_PUBLISHABLE_KEY__?: string })
            .__STRIPE_PUBLISHABLE_KEY__,
      )
      if (!mounted) return
      if (!stripe) {
        setUnavailable(true)
        return
      }
      const elements = stripe.elements({
        appearance: getStripeAppearanceFromTheme(theme),
      })
      element = elements.create('address', {
        mode: 'billing',
        defaultValues: defaultCountry
          ? { address: { country: defaultCountry } }
          : undefined,
      })
      element.on('change', (event) => setValue(event.value))
      element.mount(container)
      elementsRef.current = elements
      addressElementRef.current = element
      setLoading(false)
    })()

    return () => {
      mounted = false
      element?.unmount()
      elementsRef.current = null
      addressElementRef.current = null
    }
  }, [theme, container, defaultCountry])

  const save = async (paymentMethodId: string) => {
    if (!elementsRef.current || !addressElementRef.current) return false
    const { error } = await elementsRef.current.submit()
    if (error) return false
    const { value } = await addressElementRef.current.getValue()
    await updateCardBillingAddress(sdk.forConsole.client, {
      paymentMethodId,
      country: value.address.country,
      streetAddress: value.address.line1,
      addressLine2: value.address.line2 || null,
      city: value.address.city,
      state: value.address.state || null,
      postalCode: value.address.postal_code || null,
    })
    return true
  }

  return {
    setContainer,
    loading,
    unavailable,
    country: value?.address.country || defaultCountry,
    // Cloud rejects longer postal codes, and the Address Element has no limit.
    postalCodeTooLong: (value?.address.postal_code.length ?? 0) > 10,
    save,
  }
}

export function CardAddressFields({
  form,
}: {
  form: ReturnType<typeof useCardAddressForm>
}) {
  const t = useT()
  return (
    <>
      <div className="relative min-h-[200px]">
        <div ref={form.setContainer} />
        {form.loading && (
          <div className="absolute inset-0 flex items-center justify-center">
            <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
          </div>
        )}
      </div>
      {form.postalCodeTooLong && (
        <div
          className={cn(
            'mt-4 rounded-lg border px-3 py-2',
            warningAlertContainerClassName,
          )}
        >
          <p className={warningAlertTextClassName}>
            {t('Postal code can be at most 10 characters.')}
          </p>
        </div>
      )}
    </>
  )
}

/** Asks for a card's billing address before it becomes an organization's primary. */
export function UpdateCardAddress({
  paymentMethodId,
  onOpenChange,
  onSuccess,
}: {
  paymentMethodId: string
  onOpenChange: (open: boolean) => void
  onSuccess: () => void
}) {
  const t = useT()
  const form = useCardAddressForm()
  const [saving, setSaving] = useState(false)

  const handleSave = async () => {
    setSaving(true)
    try {
      if (await form.save(paymentMethodId)) onSuccess()
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to save billing address')))
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-left">
          <DialogTitle>{t('Add a billing address')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t('Invoices use the billing address of the primary card.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="px-6 pb-4 pt-4">
          <CardAddressFields form={form} />
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={saving}
          >
            {t('Cancel')}
          </Button>
          <Button
            onClick={handleSave}
            disabled={form.loading || saving || form.postalCodeTooLong}
          >
            {t('Save')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

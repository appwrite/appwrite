import { useEffect, useRef, useState } from 'react'
import type { StripeAddressElement, StripeElements } from '@stripe/stripe-js'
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
 * Saves a billing address on a card with Stripe's Address Element. `blocking`
 * drops every way to close it: an organization's primary card must have one.
 */
export function UpdateCardAddress({
  open,
  paymentMethodId,
  blocking = false,
  onOpenChange,
  onSuccess,
}: {
  open: boolean
  paymentMethodId: string
  blocking?: boolean
  onOpenChange?: (open: boolean) => void
  onSuccess: () => void
}) {
  const t = useT()
  const { theme } = useTheme()
  // State, not a ref: the dialog portal attaches the node after this effect first runs.
  const [container, setContainer] = useState<HTMLDivElement | null>(null)
  const elementsRef = useRef<StripeElements | null>(null)
  const addressElementRef = useRef<StripeAddressElement | null>(null)
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  // Cloud rejects longer postal codes, and the Address Element has no limit.
  const [postalCodeTooLong, setPostalCodeTooLong] = useState(false)

  useEffect(() => {
    if (!open || !container) return
    let mounted = true
    let element: StripeAddressElement | null = null
    setLoading(true)

    void (async () => {
      const stripe = await getStripeInstance(
        getRuntimeConfig().stripePublishableKey ||
          (window as Window & { __STRIPE_PUBLISHABLE_KEY__?: string })
            .__STRIPE_PUBLISHABLE_KEY__,
      )
      if (!mounted || !stripe) return
      const elements = stripe.elements({
        appearance: getStripeAppearanceFromTheme(theme),
      })
      element = elements.create('address', { mode: 'billing' })
      element.on('change', ({ value }) =>
        setPostalCodeTooLong(value.address.postal_code.length > 10),
      )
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
  }, [open, theme, container])

  const handleSave = async () => {
    if (!elementsRef.current || !addressElementRef.current) return
    setSaving(true)
    try {
      const { error } = await elementsRef.current.submit()
      if (error) return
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
      onSuccess()
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to save billing address')))
    } finally {
      setSaving(false)
    }
  }

  const preventClose = (event: Event) => {
    if (blocking) event.preventDefault()
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!blocking) onOpenChange?.(next)
      }}
    >
      <DialogContent
        className="sm:max-w-md p-0"
        showCloseButton={!blocking}
        onInteractOutside={preventClose}
        onEscapeKeyDown={preventClose}
      >
        <DialogHeader className="px-6 pt-6 pb-4 text-left">
          <DialogTitle>{t('Add a billing address')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t('Invoices use the billing address of the primary card.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="px-6 pb-4 pt-4">
          <div className="relative min-h-[200px]">
            <div ref={setContainer} />
            {loading && (
              <div className="absolute inset-0 flex items-center justify-center">
                <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
              </div>
            )}
          </div>
          {postalCodeTooLong && (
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
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          {!blocking && (
            <Button
              variant="outline"
              onClick={() => onOpenChange?.(false)}
              disabled={saving}
            >
              {t('Cancel')}
            </Button>
          )}
          <Button
            onClick={handleSave}
            disabled={loading || saving || postalCodeTooLong}
          >
            {t('Save')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

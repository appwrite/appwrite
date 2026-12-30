import { useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { ADDON_KEY_DOMAIN_PROTECTION } from '@/lib/billing/addons'
import { enableAddon, refreshAddonQueries } from '@/lib/billing/enable-addon'
import {
  createDomainProtection,
  deleteDomainAddon,
} from '@/lib/domains/protection'
import { useT } from '@/lib/i18n/translate'
import {
  domainProtectionPriceQueryOptions,
  useOrganizationById,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

type DomainProtectionDialogProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  domainId: string
  organizationId: string
  /** The add-on to cancel. Without it, the dialog buys one. */
  addonId?: string
}

export function DomainProtectionDialog({
  open,
  onOpenChange,
  domainId,
  organizationId,
  addonId,
}: DomainProtectionDialogProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const { organization } = useOrganizationById(organizationId)
  const { data: price, error: priceError } = useQuery(
    domainProtectionPriceQueryOptions(open && !addonId ? domainId : null),
  )
  const [submitting, setSubmitting] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const target = { scope: 'domain', domainId } as const
  const shownError = error ?? (priceError ? getErrorMessage(priceError) : null)

  const handleOpenChange = (next: boolean) => {
    if (submitting) return
    setError(null)
    onOpenChange(next)
  }

  const handleSubmit = async () => {
    setSubmitting(true)
    setError(null)
    try {
      if (addonId) {
        await deleteDomainAddon(domainId, addonId)
        await refreshAddonQueries(
          queryClient,
          target,
          ADDON_KEY_DOMAIN_PROTECTION,
          organizationId,
        )
        toast.success(t('Domain Protection will end when this domain renews'))
      } else {
        await enableAddon({
          target,
          addonKey: ADDON_KEY_DOMAIN_PROTECTION,
          organizationId,
          paymentMethodId: organization?.paymentMethodId,
          missingPaymentMethodMessage: t(
            'Add a payment method to your organization before enabling this addon.',
          ),
          queryClient,
          create: () => createDomainProtection(domainId),
        })
        toast.success(t('Domain Protection has been enabled'))
      }
      onOpenChange(false)
    } catch (submitError) {
      setError(getErrorMessage(submitError))
      // A payment that was started but not finished is shown on the card
      await refreshAddonQueries(
        queryClient,
        target,
        ADDON_KEY_DOMAIN_PROTECTION,
      )
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-md p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-left">
          <DialogTitle>
            {addonId
              ? t('Cancel Domain Protection')
              : t('Enable Domain Protection')}
          </DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {addonId
              ? t(
                  'It stays on until this domain renews, and is not charged again. DNSSEC then turns off in steps that keep your domain working.',
                )
              : t(
                  'You pay now for the time until this domain expires. After that, it is charged every year when the domain renews.',
                )}
          </DialogDescription>
        </DialogHeader>
        {!addonId && price ? (
          <>
            <div className="border-t border-border" />
            <div className="px-6 py-4">
              <div className="rounded-lg border border-border p-4 space-y-3">
                <div className="flex items-center justify-between gap-3 text-[13px]">
                  <span>{t('Domain Protection')}</span>
                  <span className="tabular-nums">
                    {t('{price}/year').replace(
                      '{price}',
                      formatCurrency(price.yearlyPrice, price.currency),
                    )}
                  </span>
                </div>
                <div className="border-t border-border" />
                <div className="flex items-center justify-between gap-3 text-[13px] font-medium">
                  <span>{t('Due today (prorated)')}</span>
                  <span className="tabular-nums">
                    {formatCurrency(price.proratedAmount, price.currency)}
                  </span>
                </div>
                <p className="text-[12px] text-muted-foreground text-end">
                  {t('* Plus applicable tax and fees')}
                </p>
              </div>
            </div>
          </>
        ) : null}
        {shownError ? (
          <p className="px-6 pb-4 text-[13px] text-destructive">{shownError}</p>
        ) : null}
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <Button
            variant="outline"
            disabled={submitting}
            onClick={() => handleOpenChange(false)}
          >
            {addonId ? t('Keep add-on') : t('Cancel')}
          </Button>
          <Button
            disabled={submitting || (!addonId && !price)}
            onClick={() => void handleSubmit()}
          >
            {addonId ? t('Cancel Domain Protection') : t('Enable')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

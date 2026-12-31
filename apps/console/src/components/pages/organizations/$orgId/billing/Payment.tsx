import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { cn } from '@/lib/utils'
import { PaymentMethodForm } from './PaymentMethodForm'
import { useT } from '@/lib/i18n/translate'

interface PaymentModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  organizationId?: string
  isBackup?: boolean
  onSuccess?: (paymentMethodId: string) => void
  /** A card could not be added or the form could not load (for analytics). */
  onError?: (error: unknown) => void
  /** When true, dialog and overlay use z-[9999] so they appear above fullscreen wizards */
  elevatedForWizard?: boolean
}

export function PaymentModal({
  open,
  onOpenChange,
  organizationId,
  isBackup = false,
  onSuccess,
  onError,
  elevatedForWizard = false,
}: PaymentModalProps) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={cn(
          // Stripe adds billing address fields once a card is entered, so cap
          // the dialog to the viewport and scroll it.
          'sm:max-w-md p-0 max-h-[calc(100dvh-2rem)] overflow-auto overscroll-contain',
          elevatedForWizard && 'z-[9999]',
        )}
        overlayClassName={elevatedForWizard ? 'z-[9999]' : undefined}
      >
        <DialogHeader className="px-6 pt-6 text-start">
          <DialogTitle>{t('Add payment method')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t('Enter your card details to add a new payment method.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />

        <div className="pt-4">
          <PaymentMethodForm
            open={open}
            organizationId={organizationId}
            isBackup={isBackup}
            onSuccess={(paymentMethodId) => {
              onOpenChange(false)
              onSuccess?.(paymentMethodId)
            }}
            onCancel={() => onOpenChange(false)}
            onError={onError}
            variant="dialog"
          />
        </div>
      </DialogContent>
    </Dialog>
  )
}

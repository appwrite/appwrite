import { useState } from 'react'
import { Plus } from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { AddressModal } from '@/components/pages/account/Payments/Address'
import { useT } from '@/lib/i18n/translate'

/**
 * The address on the organization's invoices, picked from the account's own
 * addresses: the API rejects one saved by another member.
 */
export function BillingAddress({
  addresses,
  selectedId,
  onSelect,
  disabled,
}: {
  addresses: Models.BillingAddress[]
  selectedId: string | undefined
  onSelect: (id: string) => void
  disabled: boolean
}) {
  const t = useT()
  const [modal, setModal] = useState<'add' | 'edit' | null>(null)
  const selected = addresses.find((address) => address.$id === selectedId)

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-4">
        <Label htmlFor="billing-address" className="text-[13px] font-medium">
          {t('Billing address')}
        </Label>
        <Button
          variant="ghost"
          size="sm"
          className="h-7 px-2 text-[12px]"
          onClick={() => setModal('add')}
          disabled={disabled}
        >
          <Plus className="size-3.5" />
          {t('Add address')}
        </Button>
      </div>
      {addresses.length > 0 ? (
        <Select value={selectedId} onValueChange={onSelect} disabled={disabled}>
          <SelectTrigger
            id="billing-address"
            className="h-9 w-full text-[13px]"
          >
            <SelectValue placeholder={t('Select billing address')} />
          </SelectTrigger>
          <SelectContent className="z-[9999]">
            {addresses.map((address) => (
              <SelectItem key={address.$id} value={address.$id}>
                {[
                  address.streetAddress,
                  address.addressLine2,
                  address.city,
                  address.state,
                  address.postalCode,
                  address.country,
                ]
                  .filter(Boolean)
                  .join(', ')}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      ) : (
        <p className="text-[12px] text-muted-foreground">
          {t('Add the address to show on your invoices.')}
        </p>
      )}
      {selected?.country === 'IN' && !selected.state ? (
        <p className="text-[12px] text-destructive">
          {t('GST invoices need a state on this address.')}{' '}
          <button
            type="button"
            className="cursor-pointer underline underline-offset-2"
            onClick={() => setModal('edit')}
            disabled={disabled}
          >
            {t('Edit address')}
          </button>
        </p>
      ) : null}
      {/* No organizationId: the plan change attaches the address itself. */}
      <AddressModal
        open={modal !== null}
        onOpenChange={(open) => {
          if (!open) setModal(null)
        }}
        address={modal === 'edit' ? selected : undefined}
        elevatedForWizard
        onSuccess={(address) => {
          if (address?.$id) onSelect(address.$id)
        }}
      />
    </div>
  )
}

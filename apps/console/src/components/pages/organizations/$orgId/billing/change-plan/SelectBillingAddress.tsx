import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Plus } from 'lucide-react'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'
import type { Models } from '@appwrite.io/console'
import { useT } from '@/lib/i18n/translate'

interface SelectBillingAddressProps {
  addresses: Models.BillingAddress[]
  selectedAddressId: string
  onAddressSelect: (billingAddressId: string) => void
  onAddAddress: () => void
  taxId: string
  onTaxIdChange: (taxId: string) => void
  registeredBusiness: boolean
  onRegisteredBusinessChange: (registeredBusiness: boolean) => void
}

export function SelectBillingAddress({
  addresses,
  selectedAddressId,
  onAddressSelect,
  onAddAddress,
  taxId,
  onTaxIdChange,
  registeredBusiness,
  onRegisteredBusinessChange,
}: SelectBillingAddressProps) {
  const t = useT()
  const selectedAddress = addresses.find((a) => a.$id === selectedAddressId)
  const isIndia = selectedAddress?.country === 'IN'

  const addressLabel = (a: Models.BillingAddress) =>
    [a.streetAddress, a.addressLine2, a.city, a.state, a.postalCode, a.country]
      .filter(Boolean)
      .join(', ') || a.$id

  return (
    <div className="space-y-4 pt-4 border-t border-border">
      <div>
        <Label
          htmlFor="billing-address"
          className="text-[13px] font-medium mb-2 block"
        >
          {t('Billing address')} <span className="text-destructive">*</span>
        </Label>
        {addresses.length > 0 ? (
          <Select
            value={selectedAddressId || undefined}
            onValueChange={onAddressSelect}
          >
            <SelectTrigger id="billing-address" className="h-9 text-[13px]">
              <SelectValue placeholder={t('Select billing address')} />
            </SelectTrigger>
            <SelectContent className="z-[9999]">
              {addresses.map((a) => (
                <SelectItem key={a.$id} value={a.$id}>
                  {addressLabel(a)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <div className="rounded-md border border-border bg-background px-3 py-2 text-[13px] text-muted-foreground">
            {t('No billing addresses on file.')}
          </div>
        )}
        {isIndia && !selectedAddress?.state ? (
          <p className="text-[12px] text-destructive mt-1">
            {t('Add a state to this address for GST invoices.')}
          </p>
        ) : null}
        <Button
          variant="ghost"
          size="sm"
          className="mt-3 h-8 text-[13px]"
          onClick={onAddAddress}
        >
          <Plus className="me-1.5 h-4 w-4" />
          {t('Add billing address')}
        </Button>
      </div>

      {isIndia ? (
        <div className="pt-4 border-t border-border space-y-4">
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label
                htmlFor="registered-business"
                className="text-[13px] font-medium"
              >
                {t('Registered business?')}
              </Label>
              <p className="text-[12px] text-muted-foreground mt-1">
                {t('Add your GSTIN to claim input tax credit on invoices.')}
              </p>
            </div>
            <Switch
              id="registered-business"
              checked={registeredBusiness}
              onCheckedChange={onRegisteredBusinessChange}
            />
          </div>
          {registeredBusiness ? (
            <div>
              <Label htmlFor="tax-id" className="text-[13px] font-medium">
                {t('GSTIN')} <span className="text-destructive">*</span>
              </Label>
              <Input
                id="tax-id"
                value={taxId}
                onChange={(e) => onTaxIdChange(e.target.value.toUpperCase())}
                placeholder="22AAAAA0000A1Z5"
                maxLength={15}
                className="mt-2 h-9 text-[13px]"
              />
              {taxId && !GSTIN_PATTERN.test(taxId) ? (
                <p className="text-[12px] text-destructive mt-1">
                  {t('Enter a valid 15-character GSTIN.')}
                </p>
              ) : null}
            </div>
          ) : null}
        </div>
      ) : (
        <div className="pt-4 border-t border-border">
          <Label htmlFor="tax-id" className="text-[13px] font-medium">
            {t('Tax ID (Optional)')}
          </Label>
          <Input
            id="tax-id"
            value={taxId}
            onChange={(e) => onTaxIdChange(e.target.value)}
            placeholder={t('Enter tax identification number')}
            className="mt-2 h-9 text-[13px]"
          />
          <p className="text-[12px] text-muted-foreground mt-1">
            {t('For business accounts, enter your tax identification number')}
          </p>
        </div>
      )}
    </div>
  )
}

import { useRef } from 'react'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'
import { useT } from '@/lib/i18n/translate'

/**
 * Whether the organization buys as a business, and its tax ID. It belongs to
 * the order and its invoices, not to a card, so it sits in the summary beside
 * the budget cap and applies to a saved card and a new one alike.
 */
export function BusinessPurchase({
  enabled,
  onEnabledChange,
  taxId,
  onTaxIdChange,
  gstin,
  disabled,
}: {
  enabled: boolean
  onEnabledChange: (enabled: boolean) => void
  taxId: string
  onTaxIdChange: (taxId: string) => void
  /** An Indian billing address: the tax ID is a GSTIN, checked here. */
  gstin: boolean
  disabled: boolean
}) {
  const t = useT()
  const inputRef = useRef<HTMLInputElement>(null)
  const invalid = gstin && !GSTIN_PATTERN.test(taxId.trim())

  return (
    <div className="space-y-3">
      <div className="flex items-start justify-between gap-4">
        <div>
          <Label htmlFor="business-purchase" className="text-[13px] font-medium">
            {t('Buying for a business')}
          </Label>
          <p className="mt-0.5 text-[12px] leading-5 text-muted-foreground">
            {t('Add your tax ID to every invoice for this organization.')}
          </p>
        </div>
        <Switch
          id="business-purchase"
          checked={enabled}
          disabled={disabled}
          onCheckedChange={(checked) => {
            onEnabledChange(checked)
            if (checked) requestAnimationFrame(() => inputRef.current?.focus())
          }}
        />
      </div>
      {enabled ? (
        <div className="space-y-2">
          <Label htmlFor="tax-id" className="text-[12px] text-muted-foreground">
            {gstin ? t('GSTIN') : t('Tax ID')}
          </Label>
          <Input
            ref={inputRef}
            id="tax-id"
            value={taxId}
            onChange={(event) => onTaxIdChange(event.target.value)}
            placeholder={
              gstin ? '22AAAAA0000A1Z5' : t('VAT, GST, EIN or ABN number')
            }
            aria-invalid={invalid}
            disabled={disabled}
            className="h-9 text-[13px]"
          />
          {invalid ? (
            <p className="text-[12px] text-destructive">
              {!taxId.trim()
                ? t('Enter a GSTIN to buy for a business.')
                : t('Enter a valid 15-character GSTIN.')}
            </p>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}

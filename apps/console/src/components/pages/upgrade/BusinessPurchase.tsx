import { useRef } from 'react'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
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
  disabled,
}: {
  enabled: boolean
  onEnabledChange: (enabled: boolean) => void
  taxId: string
  onTaxIdChange: (taxId: string) => void
  disabled: boolean
}) {
  const t = useT()
  const inputRef = useRef<HTMLInputElement>(null)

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
            {t('Tax ID')}
          </Label>
          <Input
            ref={inputRef}
            id="tax-id"
            value={taxId}
            onChange={(event) => onTaxIdChange(event.target.value)}
            placeholder={t('VAT, GST, EIN or ABN number')}
            disabled={disabled}
            className="h-9 text-[13px]"
          />
        </div>
      ) : null}
    </div>
  )
}

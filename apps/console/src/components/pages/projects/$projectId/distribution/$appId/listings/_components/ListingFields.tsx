import type { DistributionPlatform } from '@appwrite.io/console'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import {
  LISTING_FIELD_LABELS,
  LISTING_FIELDS,
  MULTILINE_LISTING_FIELDS,
  URL_LISTING_FIELDS,
  type ListingField,
  type ListingText,
} from '@/lib/distribution/listings'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type ListingFieldsProps = {
  id: string
  platform: DistributionPlatform
  draft: ListingText
  onChange: (draft: ListingText) => void
  disabled?: boolean
}

const FIELD_HINTS: Partial<Record<ListingField, string>> = {
  keywords: 'Separate keywords with commas.',
  promotionalText:
    'Shown above the description. Change it without a new version.',
}

export function ListingFields({
  id,
  platform,
  draft,
  onChange,
  disabled = false,
}: ListingFieldsProps) {
  const t = useT()
  return (
    <div className="space-y-4">
      {LISTING_FIELDS[platform].map((field) => {
        const inputId = `${id}-${field}`
        const value = draft[field] ?? ''
        const hint = FIELD_HINTS[field]
        const change = (next: string) => onChange({ ...draft, [field]: next })
        const url = URL_LISTING_FIELDS.includes(field)
        return (
          <div key={field} className="space-y-2">
            <Label htmlFor={inputId} className="text-[13px]">
              {t(LISTING_FIELD_LABELS[field])}
            </Label>
            {MULTILINE_LISTING_FIELDS.includes(field) ? (
              <Textarea
                id={inputId}
                value={value}
                onChange={(event) => change(event.target.value)}
                disabled={disabled}
                dir="auto"
                className={cn(
                  'text-[13px]',
                  field === 'description' ? 'min-h-32' : 'min-h-20',
                )}
              />
            ) : (
              <Input
                id={inputId}
                type="text"
                inputMode={url ? 'url' : undefined}
                value={value}
                onChange={(event) => change(event.target.value)}
                disabled={disabled}
                dir={url ? 'ltr' : 'auto'}
                placeholder={url ? 'https://example.com' : undefined}
                spellCheck={!url}
                autoComplete="off"
                className="h-9 text-[13px]"
              />
            )}
            {hint ? (
              <p className="text-[12px] text-muted-foreground">{t(hint)}</p>
            ) : null}
          </div>
        )
      })}
    </div>
  )
}

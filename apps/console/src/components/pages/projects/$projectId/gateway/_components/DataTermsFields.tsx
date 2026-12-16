import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import type { AIRegion } from '@/lib/appwrite/ai'
import { AI_REGIONS } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** The data terms a project declares for a provider of its own. */
export type DataTermsValue = {
  retention: boolean
  training: boolean
  region: AIRegion | null
}

/** What the API assumes of a provider that declares nothing. */
export const DEFAULT_DATA_TERMS: DataTermsValue = {
  retention: true,
  training: true,
  region: null,
}

/** Select value for "no region": the API takes null, a select item can't. */
const REGION_NOT_DECLARED = 'not-declared'

interface DataTermsFieldsProps {
  value: DataTermsValue
  onChange: (value: DataTermsValue) => void
  disabled?: boolean
  /** Prefix of the field IDs, so two forms never share one. */
  idPrefix?: string
  className?: string
}

/**
 * The `retention`, `training` and `region` params of a provider: what the
 * project's contract with the provider says about the data it is sent.
 */
export function DataTermsFields({
  value,
  onChange,
  disabled = false,
  idPrefix = 'gateway-provider',
  className,
}: DataTermsFieldsProps) {
  const t = useT()
  const retentionId = `${idPrefix}-retention`
  const trainingId = `${idPrefix}-training`
  const regionId = `${idPrefix}-region`

  return (
    <div className={cn('space-y-4', className)}>
      <div className="flex items-start justify-between gap-3 rounded-lg border border-border bg-card px-4 py-3">
        <div className="min-w-0 space-y-0.5">
          <Label htmlFor={retentionId}>
            {t('Provider may keep request data')}
          </Label>
          <p className="text-[12px] text-muted-foreground">
            {t(
              'Turn off only when your contract guarantees that no request data is kept.',
            )}
          </p>
        </div>
        <Switch
          id={retentionId}
          checked={value.retention}
          onCheckedChange={(retention) => onChange({ ...value, retention })}
          disabled={disabled}
        />
      </div>

      <div className="flex items-start justify-between gap-3 rounded-lg border border-border bg-card px-4 py-3">
        <div className="min-w-0 space-y-0.5">
          <Label htmlFor={trainingId}>
            {t('Provider may train on request data')}
          </Label>
          <p className="text-[12px] text-muted-foreground">
            {t(
              'Turn off only when your contract excludes training on your data.',
            )}
          </p>
        </div>
        <Switch
          id={trainingId}
          checked={value.training}
          onCheckedChange={(training) => onChange({ ...value, training })}
          disabled={disabled}
        />
      </div>

      <div className="space-y-2">
        <Label htmlFor={regionId}>{t('Region')}</Label>
        <Select
          value={value.region ?? REGION_NOT_DECLARED}
          onValueChange={(next) =>
            onChange({
              ...value,
              region:
                AI_REGIONS.find((region) => region.id === next)?.id ?? null,
            })
          }
          disabled={disabled}
        >
          <SelectTrigger id={regionId} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={REGION_NOT_DECLARED}>
              {t('Not declared')}
            </SelectItem>
            {AI_REGIONS.map((region) => (
              <SelectItem key={region.id} value={region.id}>
                {t(region.label)} ({region.id.toUpperCase()})
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <p className="text-[12px] text-muted-foreground">
          {t('Where the provider processes requests, under your contract.')}
        </p>
      </div>
    </div>
  )
}

import { Info } from 'lucide-react'
import { FrameworkIcon } from '@/components/global/shared/FrameworkIcon'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import type { Models } from '@appwrite.io/console'
import { useT } from '@/lib/i18n/translate'

/** The select value for a classic Appwrite function (the API stores `''`). */
export const NO_FRAMEWORK = 'none'

export function frameworkParam(value: string): string {
  return value === NO_FRAMEWORK ? '' : value
}

/**
 * A field still holding the previous framework's default follows the new
 * framework; anything the owner typed is kept.
 */
export function nextFrameworkDefault(
  value: string,
  previousDefault: string | undefined,
  nextDefault: string | undefined,
): string {
  if (value.trim() && value !== previousDefault) return value
  return nextDefault ?? ''
}

export function FrameworkSelect({
  frameworks,
  value,
  onChange,
  disabled,
}: {
  frameworks: Models.FunctionFramework[]
  value: string
  onChange: (value: string) => void
  disabled?: boolean
}) {
  const t = useT()
  const selected = frameworks.find((f) => f.key === value)

  if (frameworks.length === 0) return null

  return (
    <div className="space-y-2">
      <Label htmlFor="framework" className="text-[13px]">
        {t('Framework')}
      </Label>
      <Select value={value} onValueChange={onChange} disabled={disabled}>
        <SelectTrigger
          id="framework"
          className="h-9 text-[13px]"
          aria-label={t('Framework')}
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NO_FRAMEWORK}>
            {t('None (Appwrite function)')}
          </SelectItem>
          {frameworks.map((framework) => (
            <SelectItem key={framework.key} value={framework.key}>
              <div className="flex items-center gap-2">
                <span aria-hidden>
                  <FrameworkIcon framework={framework.key} size="sm" />
                </span>
                {framework.name}
              </div>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {selected ? (
        <p className="flex gap-1.5 text-[11px] text-muted-foreground">
          <Info className="mt-0.5 size-3 shrink-0" aria-hidden />
          <span>
            {selected.name}: {t('Deploy your existing app as is.')}{' '}
            {/* The list has no field for how an app starts: Python (WSGI) apps are served by the runtime. */}
            {selected.runtimes.some((runtime) => runtime.startsWith('python-'))
              ? t('The runtime serves it for you.')
              : t('It must listen on process.env.PORT.')}{' '}
            {t(
              'Events and schedules arrive as POST /, with the x-appwrite-trigger header.',
            )}
          </span>
        </p>
      ) : null}
    </div>
  )
}

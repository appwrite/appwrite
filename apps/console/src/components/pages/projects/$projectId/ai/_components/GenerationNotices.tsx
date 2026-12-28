import type { ReactNode } from 'react'
import { AlertCircle, Info } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { AI_GENERATION_ERROR_DESCRIPTIONS } from '@/lib/ai/generations'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** A neutral note about what a generation shows, or why it shows nothing. */
export function GenerationNote({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return (
    <div
      className={cn(
        'flex items-start gap-2 rounded-lg border border-border bg-muted/30 px-4 py-3 text-[13px] text-muted-foreground',
        className,
      )}
    >
      <Info className="mt-0.5 h-4 w-4 shrink-0" />
      <div className="min-w-0">{children}</div>
    </div>
  )
}

/**
 * Why a generation failed. The API keeps the type of the error only, so what
 * it means comes from the Console: a type it doesn't know is shown alone.
 * `message` is for an error the API has just answered with, which has one.
 * `children` is the way to fix it, such as a `GenerationErrorLink`.
 */
export function GenerationErrorAlert({
  type,
  message,
  children,
}: {
  type?: string | null
  /** A message from the API. Shown as it is, in place of the description. */
  message?: string
  children?: ReactNode
}) {
  const t = useT()
  const description = type ? AI_GENERATION_ERROR_DESCRIPTIONS[type] : undefined
  return (
    <Alert variant="destructive" className="border-destructive/30">
      <AlertCircle className="h-4 w-4" />
      <AlertDescription className="text-[13px]">
        {type ? (
          <code className="break-all font-mono text-[12px] text-foreground">
            {type}
          </code>
        ) : null}
        {message ? (
          <p>{message}</p>
        ) : description ? (
          <p>{t(description)}</p>
        ) : null}
        {children}
      </AlertDescription>
    </Alert>
  )
}

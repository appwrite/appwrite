import { useState } from 'react'
import { CheckCircle2, CircleAlert, Copy } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { useT } from '@/lib/i18n/translate'

/** Prefixes the messaging worker writes into `deliveryErrors`. */
const TARGET_PREFIX = 'Failed sending to target '
const TARGETS_PREFIX = 'Failed sending to targets with error: '
const ERROR_SEPARATOR = ' with error: '

interface DeliveryFailure {
  error: string
  targets: string[]
}

/**
 * Providers such as FCM answer with a JSON body; show its message, not the
 * raw payload. Anything else is shown as written.
 */
function readableError(error: string): string {
  if (!error.startsWith('{')) return error
  try {
    const body = JSON.parse(error)
    const message =
      body?.error?.message ??
      body?.message ??
      (typeof body?.error === 'string' ? body.error : null)
    return typeof message === 'string' && message ? message : error
  } catch {
    return error
  }
}

/**
 * Groups worker lines by their error, so a push send that hits many expired
 * tokens shows one error with its targets instead of the same line repeated.
 */
function groupFailures(lines: string[]): DeliveryFailure[] {
  const failures = new Map<string, DeliveryFailure>()

  for (const line of lines) {
    let error = line.trim()
    let target: string | null = null

    if (error.startsWith(TARGETS_PREFIX)) {
      error = error.slice(TARGETS_PREFIX.length)
    } else if (error.startsWith(TARGET_PREFIX)) {
      const rest = error.slice(TARGET_PREFIX.length)
      const separator = rest.indexOf(ERROR_SEPARATOR)
      if (separator > 0) {
        target = rest.slice(0, separator)
        error = rest.slice(separator + ERROR_SEPARATOR.length)
      }
    }

    const key = readableError(error.trim())
    const failure = failures.get(key) ?? { error: key, targets: [] }
    if (target) failure.targets.push(target)
    failures.set(key, failure)
  }

  return [...failures.values()]
}

export function MessageErrorDialog({
  errors,
  onClose,
}: {
  errors: string[] | null
  onClose: () => void
}) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  const failures = groupFailures(errors ?? [])

  const copyAll = () => {
    navigator.clipboard.writeText((errors ?? []).join('\n'))
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }

  return (
    <Dialog open={errors !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-lg p-0 gap-0 grid-cols-[minmax(0,1fr)]">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Message error')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t('The message failed to deliver. See the details below.')}
          </DialogDescription>
        </DialogHeader>

        <div className="border-t border-border px-6 py-4">
          <ul className="max-h-[min(360px,50dvh)] divide-y divide-border overflow-y-auto rounded-md border border-border">
            {failures.map((failure) => (
              <li key={failure.error} className="flex gap-3 p-3">
                <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40">
                  <CircleAlert className="h-3.5 w-3.5 text-destructive" />
                </span>
                <div className="min-w-0 flex-1 pt-1">
                  <p className="text-[13px] font-medium text-foreground [overflow-wrap:anywhere]">
                    {failure.error || t('Unknown error')}
                  </p>
                  {failure.targets.length > 0 && (
                    <div className="mt-1.5 flex flex-col gap-0.5">
                      <p className="text-[12px] text-muted-foreground">
                        {failure.targets.length === 1
                          ? t('Target')
                          : t('Targets')}
                        {failure.targets.length > 1 && (
                          <span className="ms-1.5 tabular-nums">
                            {failure.targets.length}
                          </span>
                        )}
                      </p>
                      {failure.targets.map((target, index) => (
                        <div
                          key={`${target}-${index}`}
                          className="flex min-w-0 -ms-2.5"
                          title={target}
                        >
                          <CopyableId
                            id={target}
                            variant="inline"
                            size="md"
                            constrainToContainer
                            showCopyOnHover={false}
                            className="py-1 text-muted-foreground"
                          />
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </li>
            ))}
          </ul>
        </div>

        <div className="flex items-center justify-between gap-2 border-t border-border bg-muted/30 px-6 py-4">
          <Button variant="ghost" size="sm" onClick={copyAll}>
            {copied ? (
              <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
            {copied ? t('Copied') : t('Copy')}
          </Button>
          <Button variant="outline" onClick={onClose}>
            {t('Close')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

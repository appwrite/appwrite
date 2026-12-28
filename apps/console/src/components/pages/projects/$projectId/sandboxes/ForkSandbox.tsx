import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { IdInput } from '@/components/ui/id-input'
import { Label } from '@/components/ui/label'
import type { Sandbox } from '@/lib/appwrite/sandboxes'
import { useT } from '@/lib/i18n/translate'

interface ForkSandboxProps {
  sandbox: Sandbox
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Called with the fork's ID, or undefined to generate one. */
  onFork: (forkId: string | undefined) => void
  isLoading?: boolean
}

/**
 * Fork a sandbox: a new one starts from its files as they are now. The only
 * choice is the fork's ID; everything else is the source's.
 */
export function ForkSandbox({
  sandbox,
  open,
  onOpenChange,
  onFork,
  isLoading = false,
}: ForkSandboxProps) {
  const t = useT()
  const [forkId, setForkId] = useState<string | undefined>(undefined)

  useEffect(() => {
    if (!open) setForkId(undefined)
  }, [open])

  const handleOpenChange = (next: boolean) => {
    if (isLoading) return
    onOpenChange(next)
  }

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    onFork(forkId)
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-lg p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Fork sandbox')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'A new sandbox starts with every file this one has now, and the same size, timeouts and variables. From then on the two are independent. Running processes are not copied.',
            )}
            {sandbox.status === 'ready' &&
              ` ${t('Its files are saved first, which pauses new requests to it for a moment.')}`}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />

        <form onSubmit={handleSubmit}>
          <div className="px-6 py-4 space-y-2">
            <Label htmlFor="sandbox-fork-id">{t('Sandbox ID')}</Label>
            <IdInput
              id="sandbox-fork-id"
              value={forkId}
              onChange={setForkId}
              maxLength={36}
              disabled={isLoading}
              placeholder={t('Leave blank to auto-generate')}
            />
          </div>

          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              onClick={() => handleOpenChange(false)}
              disabled={isLoading}
            >
              {t('Cancel')}
            </Button>
            <Button type="submit" disabled={isLoading}>
              {t('Fork')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}

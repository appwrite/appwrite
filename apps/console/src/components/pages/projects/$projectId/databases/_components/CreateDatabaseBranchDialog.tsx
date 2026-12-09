import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import {
  DATABASE_BRANCH_EXPIRY_OPTIONS,
  DATABASE_BRANCH_NAME_MAX_LENGTH,
  DEFAULT_DATABASE_BRANCH_EXPIRY,
  databaseBranchExpiryTtl,
  isValidDatabaseBranchName,
  type DatabaseBranchExpiry,
} from '@/lib/databases/database-branches'
import type { CreateDatabaseBranchInput } from '@/lib/react-query/hooks/dedicated-database-branches'

type CreateDatabaseBranchDialogProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  onCreate: (input: CreateDatabaseBranchInput) => void
  isCreating: boolean
  notice?: string | null
}

export function CreateDatabaseBranchDialog({
  open,
  onOpenChange,
  onCreate,
  isCreating,
  notice,
}: CreateDatabaseBranchDialogProps) {
  const t = useT()
  const [name, setName] = useState('')
  const [expiry, setExpiry] = useState<DatabaseBranchExpiry>(
    DEFAULT_DATABASE_BRANCH_EXPIRY,
  )

  useEffect(() => {
    if (!open) return
    setName('')
    setExpiry(DEFAULT_DATABASE_BRANCH_EXPIRY)
  }, [open])

  const trimmedName = name.trim()
  const nameInvalid =
    trimmedName !== '' && !isValidDatabaseBranchName(trimmedName)
  const canCreate = trimmedName !== '' && !nameInvalid && !isCreating

  const handleCreate = () => {
    if (!canCreate) return
    onCreate({ name: trimmedName, ttl: databaseBranchExpiryTtl(expiry) })
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!isCreating) onOpenChange(nextOpen)
      }}
    >
      <DialogContent className="sm:max-w-md p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Create branch')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'A branch is a full copy of this database. It sleeps when idle and wakes when you connect.',
            )}
          </DialogDescription>
          {notice ? (
            <p className="text-[13px] mt-2 text-muted-foreground">{notice}</p>
          ) : null}
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-4 px-6 py-4">
          <div className="space-y-2">
            <Label htmlFor="database-branch-name" className="text-[13px]">
              {t('Branch name')}
            </Label>
            <Input
              id="database-branch-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault()
                  handleCreate()
                }
              }}
              placeholder="feature-checkout"
              className="h-9 text-[13px]"
              maxLength={DATABASE_BRANCH_NAME_MAX_LENGTH}
              aria-invalid={nameInvalid}
              aria-describedby="database-branch-name-hint"
              disabled={isCreating}
              autoFocus
            />
            <p
              id="database-branch-name-hint"
              className={cn(
                'text-[12px]',
                nameInvalid ? 'text-destructive' : 'text-muted-foreground',
              )}
            >
              {t(
                'Use letters, numbers, periods, hyphens and underscores. Start and end with a letter or number.',
              )}
            </p>
          </div>
          <div className="space-y-2">
            <Label id="database-branch-expiry" className="text-[13px]">
              {t('Expiry')}
            </Label>
            <div
              role="group"
              aria-labelledby="database-branch-expiry"
              className="flex overflow-hidden rounded-md border border-border"
            >
              {DATABASE_BRANCH_EXPIRY_OPTIONS.map((option, index) => (
                <button
                  key={option.value}
                  type="button"
                  onClick={() => setExpiry(option.value)}
                  disabled={isCreating}
                  aria-pressed={expiry === option.value}
                  className={cn(
                    'flex h-9 flex-1 cursor-pointer items-center justify-center text-[12px] transition-colors disabled:cursor-not-allowed',
                    index > 0 && 'border-s border-border',
                    expiry === option.value
                      ? 'bg-muted text-foreground'
                      : 'text-muted-foreground hover:bg-muted/60',
                  )}
                >
                  {t(option.label)}
                </button>
              ))}
            </div>
          </div>
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={isCreating}
          >
            {t('Cancel')}
          </Button>
          <Button type="button" onClick={handleCreate} disabled={!canCreate}>
            {t('Create branch')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

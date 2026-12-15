import { useEffect, useState } from 'react'
import { toast } from 'sonner'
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
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import type {
  MongoSavedScriptLevel,
  MongoSavedScriptsApi,
} from '@/lib/react-query/hooks/mongo-shell'
import { MAX_SAVED_MONGO_SCRIPT_NAME_LENGTH } from '@/lib/user-prefs-keys'
import { useT } from '@/lib/i18n/translate'

/** A name to start from: the first line of the script, without its comment marks. */
export function scriptPreviewLabel(script: string): string {
  const line = script
    .split('\n')
    .map((item) => item.trim())
    .find((item) => item.length > 0)
  if (!line) return ''
  const text = line.startsWith('//') ? line.slice(2).trim() : line
  return text.slice(0, MAX_SAVED_MONGO_SCRIPT_NAME_LENGTH)
}

export function SaveMongoScriptDialog({
  open,
  onOpenChange,
  script,
  scripts,
  canSaveTeam,
  onSaved,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  script: string
  scripts: MongoSavedScriptsApi
  canSaveTeam: boolean
  onSaved: (saved: {
    id: string
    name: string
    level: MongoSavedScriptLevel
  }) => void
}) {
  const t = useT()
  const [name, setName] = useState('')
  const [level, setLevel] = useState<MongoSavedScriptLevel>('user')

  useEffect(() => {
    if (!open) return
    setName(scriptPreviewLabel(script))
    setLevel('user')
  }, [open, script])

  const save = async () => {
    const trimmed = name.trim()
    if (!trimmed || scripts.isSaving) return
    const savedLevel = scripts.hasTeamLevel && canSaveTeam ? level : 'user'
    try {
      const saved = await scripts.saveScript({
        name: trimmed,
        script,
        level: savedLevel,
      })
      toast.success(
        savedLevel === 'team'
          ? t('Script saved for your team')
          : t('Script saved'),
      )
      onSaved({ id: saved.id, name: saved.name, level: savedLevel })
      onOpenChange(false)
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-md">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Save script')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t('Save this script to open it again from the Scripts panel.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-4 px-6 py-4">
          {scripts.hasTeamLevel ? (
            <div className="space-y-2">
              <Label className="text-[13px]">{t('Save for')}</Label>
              <div className="flex overflow-hidden rounded-md border border-border">
                <button
                  type="button"
                  onClick={() => setLevel('user')}
                  className={cn(
                    'flex h-9 flex-1 cursor-pointer items-center justify-center text-[12px] transition-colors',
                    level === 'user'
                      ? 'bg-muted text-foreground'
                      : 'text-muted-foreground hover:bg-muted/60',
                  )}
                  aria-pressed={level === 'user'}
                >
                  {t('For me')}
                </button>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      onClick={() => canSaveTeam && setLevel('team')}
                      disabled={!canSaveTeam}
                      className={cn(
                        'flex h-9 flex-1 cursor-pointer items-center justify-center border-s border-border text-[12px] transition-colors disabled:cursor-not-allowed',
                        level === 'team'
                          ? 'bg-muted text-foreground'
                          : 'text-muted-foreground hover:bg-muted/60 disabled:opacity-50',
                      )}
                      aria-pressed={level === 'team'}
                    >
                      {t('For team')}
                    </button>
                  </TooltipTrigger>
                  {!canSaveTeam ? (
                    <TooltipContent side="top" sideOffset={4}>
                      {t('Only owners and developers can save team scripts.')}
                    </TooltipContent>
                  ) : null}
                </Tooltip>
              </div>
            </div>
          ) : null}
          <div className="space-y-2">
            <Label htmlFor="mongo-script-name" className="text-[13px]">
              {t('Script name')}
            </Label>
            <Input
              id="mongo-script-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault()
                  void save()
                }
              }}
              className="h-9 text-[13px]"
              maxLength={MAX_SAVED_MONGO_SCRIPT_NAME_LENGTH}
              disabled={scripts.isSaving}
            />
          </div>
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={scripts.isSaving}
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            onClick={() => void save()}
            disabled={!name.trim() || scripts.isSaving}
          >
            {t('Save')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

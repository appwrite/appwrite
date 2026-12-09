import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useSyncStateFromServer } from '@/hooks/use-sync-state-from-server'
import {
  PREVIEW_DATABASE_ENGINE_LABELS,
  PREVIEW_DATABASE_OFF,
  PREVIEW_DATABASE_OFF_VALUE,
  fromPreviewDatabaseSelectValue,
  toPreviewDatabaseSelectValue,
  type PreviewDatabaseOption,
} from '@/lib/databases/preview-database'
import { useT } from '@/lib/i18n/translate'
import { usePreviewDatabaseOptions } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

interface PreviewDatabaseCardProps {
  projectId: string | null | undefined
  kind: 'sites' | 'functions'
  previewDatabaseId: string
  onUpdate: (databaseId: string) => Promise<unknown>
  isPending: boolean
}

function optionLabel(option: PreviewDatabaseOption): string {
  return option.engine
    ? `${option.name} (${PREVIEW_DATABASE_ENGINE_LABELS[option.engine]})`
    : option.name
}

export function PreviewDatabaseCard({
  projectId,
  kind,
  previewDatabaseId,
  onUpdate,
  isPending,
}: PreviewDatabaseCardProps) {
  const t = useT()
  const [databaseId, setDatabaseId] = useSyncStateFromServer(previewDatabaseId)
  const { options, isLoading, error } = usePreviewDatabaseOptions(
    projectId,
    previewDatabaseId,
  )
  const hasChanges = databaseId !== previewDatabaseId
  const hasDatabases = options.length > 0

  const update = async () => {
    try {
      await onUpdate(databaseId)
      toast.success(
        databaseId === PREVIEW_DATABASE_OFF
          ? t('Preview database turned off')
          : t('Preview database updated'),
      )
    } catch (updateError: unknown) {
      setDatabaseId(previewDatabaseId)
      toast.error(
        getErrorMessage(updateError, t('Failed to update preview database')),
      )
    }
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Preview database')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {kind === 'sites'
            ? t(
                'Give each preview deployment of this site its own branch of a database, so previews never touch production data.',
              )
            : t(
                'Give each preview deployment of this function its own branch of a database, so previews never touch production data.',
              )}
        </p>
        <ul className="list-disc ps-4 mt-3 space-y-1 text-[12px] text-muted-foreground">
          <li>
            {t(
              'Preview deployments are built from any git branch other than the production branch. Each git branch gets its own database branch.',
            )}
          </li>
          <li>
            {t(
              'Production deployments are not changed and get no injected variables.',
            )}
          </li>
          <li>
            {t(
              'In preview deployments, DATABASE_URL and the APPWRITE_DATABASE_* variables are overridden to connect to the branch.',
            )}
          </li>
          <li>
            {t(
              'The first deployment from a new git branch may build before its database branch is ready, so build-time migrations should retry or run at start-up. Later pushes reuse the branch.',
            )}
          </li>
          <li>
            {t(
              'The branch is deleted when its pull request closes, or after 7 days without a push.',
            )}
          </li>
          <li>{t('Pull requests from forks do not get a preview branch.')}</li>
          <li>{t('Branch storage and running hours are billed.')}</li>
        </ul>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-2">
        <Label htmlFor={`${kind}-preview-database`} className="text-[13px]">
          {t('Database')}
        </Label>
        <Select
          value={toPreviewDatabaseSelectValue(databaseId)}
          onValueChange={(value) =>
            setDatabaseId(fromPreviewDatabaseSelectValue(value))
          }
          disabled={isPending || isLoading}
        >
          <SelectTrigger
            id={`${kind}-preview-database`}
            className="h-9 max-w-sm border-border bg-background text-[13px] text-foreground focus:ring-0"
          >
            <SelectValue placeholder={t('Off')} />
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              value={PREVIEW_DATABASE_OFF_VALUE}
              className="text-[13px]"
            >
              {t('Off')}
            </SelectItem>
            {options.map((option) => (
              <SelectItem
                key={option.id}
                value={option.id}
                className="text-[13px]"
              >
                {optionLabel(option)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {error ? (
          <p className="text-[12px] text-muted-foreground">
            {t('Databases could not be loaded. Try reloading this page.')}
          </p>
        ) : !isLoading && !hasDatabases ? (
          <p className="text-[12px] text-muted-foreground">
            {t(
              'This project has no PostgreSQL or MySQL databases yet. Create one to give previews their own branch.',
            )}
          </p>
        ) : null}
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!hasChanges || isPending}
          onClick={update}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}

import { useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { Database, Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { useDeleteMongoDatabase } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { DisabledReason } from './DisabledReason'

type MongoDatabaseDangerZoneCardProps = {
  projectId: string
  database: Models.DedicatedDatabase
  /** Permission only: delete stays available while operations are locked. */
  canWrite: boolean
}

export function MongoDatabaseDangerZoneCard({
  projectId,
  database,
  canWrite,
}: MongoDatabaseDangerZoneCardProps) {
  const t = useT()
  const navigate = useNavigate()
  const deleteMutation = useDeleteMongoDatabase(projectId)
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false)
  const [deleteConfirmation, setDeleteConfirmation] = useState('')

  const closeDialog = () => {
    setDeleteDialogOpen(false)
    setDeleteConfirmation('')
  }

  const handleDelete = () => {
    deleteMutation.mutate(database.$id, {
      onSuccess: () => {
        toast.success(t('Database deleted'))
        closeDialog()
        navigate({
          to: '/projects/$projectId/databases',
          params: { projectId },
          replace: true,
        })
      },
      onError: (error) => {
        toast.error(getErrorMessage(error, t('Failed to delete database')))
      },
    })
  }

  const confirmMatches = deleteConfirmation === database.name

  return (
    <div className="rounded-xl border border-destructive/50 bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Delete database')}
        </h3>
      </div>
      <div className="border-t border-destructive/20" />
      <div className="px-6 py-4">
        <p className="text-[13px] text-muted-foreground">
          {t(
            'Permanently delete this database and all its data. This action cannot be undone.',
          )}
        </p>
        <div className="mt-4 flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-muted">
            <Database className="h-5 w-5 text-muted-foreground" />
          </div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-[14px] font-medium text-foreground">
              {database.name}
            </p>
            <p className="text-[12px] text-muted-foreground">{database.$id}</p>
          </div>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-destructive/20 bg-destructive/5">
        <DisabledReason
          reason={
            canWrite
              ? undefined
              : t("You don't have permission to delete this database.")
          }
        >
          <Button
            variant="destructive"
            size="sm"
            className="h-9 text-[13px]"
            disabled={!canWrite || deleteMutation.isPending}
            onClick={() => setDeleteDialogOpen(true)}
          >
            <Trash2 className="me-1.5 h-4 w-4" />
            {t('Delete database')}
          </Button>
        </DisabledReason>
      </div>

      <Dialog
        open={deleteDialogOpen}
        onOpenChange={(open) => {
          if (open) setDeleteDialogOpen(true)
          else closeDialog()
        }}
      >
        <DialogContent className="sm:max-w-md p-0">
          <DialogHeader className="px-6 pt-6 pb-4 text-start">
            <DialogTitle>{t('Delete database')}</DialogTitle>
            <DialogDescription className="mt-2 text-[13px]">
              {t('Are you sure you want to delete')}{' '}
              <span className="font-medium text-foreground">
                {database.name}
              </span>
              ? {t('This action cannot be undone.')}
            </DialogDescription>
          </DialogHeader>
          <div className="border-t border-border" />
          <div className="px-6 pb-4 pt-0">
            <label
              htmlFor="mongo-delete-confirmation"
              className="text-[13px] text-muted-foreground"
            >
              {t('Type')}{' '}
              <span className="rounded bg-muted px-1.5 py-0.5 font-mono font-medium text-foreground">
                {database.name}
              </span>{' '}
              {t('to confirm')}
            </label>
            <Input
              id="mongo-delete-confirmation"
              value={deleteConfirmation}
              onChange={(e) => setDeleteConfirmation(e.target.value)}
              placeholder={t('Enter database name')}
              className="mt-2 h-9 border-border bg-background text-[13px] text-foreground placeholder:text-muted-foreground focus:border-red-500/50 focus:ring-0"
            />
          </div>
          <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            <Button
              variant="outline"
              size="sm"
              className="h-9 text-[13px]"
              onClick={closeDialog}
            >
              {t('Cancel')}
            </Button>
            <DisabledReason
              reason={
                deleteMutation.isPending || confirmMatches
                  ? undefined
                  : t('Type the database name to confirm.')
              }
            >
              <Button
                variant="destructive"
                size="sm"
                className="h-9 text-[13px]"
                disabled={!confirmMatches || deleteMutation.isPending}
                onClick={handleDelete}
              >
                {t('Delete database')}
              </Button>
            </DisabledReason>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  )
}

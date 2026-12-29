import { useEffect, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { Trash2 } from 'lucide-react'
import {
  issueQueryOptions,
  useDeleteIssue,
  useUpdateIssue,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { useT } from '@/lib/i18n/translate'
import { SettingsCard } from '../../../monitors/$monitorId/settings/Card'

const NOTES_MAX_LENGTH = 2048

/** The issue's notes for the team, and deleting it. */
export function View({
  projectId,
  issueId,
}: {
  projectId: string
  issueId: string
}) {
  const t = useT()
  const navigate = useNavigate()
  const { data: issue } = useQuery(issueQueryOptions(projectId, issueId))
  const update = useUpdateIssue(projectId)
  const remove = useDeleteIssue(projectId)
  const [notes, setNotes] = useState('')
  const [deleting, setDeleting] = useState(false)

  useEffect(() => {
    setNotes(issue?.notes ?? '')
  }, [issue?.notes])

  if (!issue) return null

  const saveNotes = () =>
    update.mutate(
      { issueId, changes: { notes } },
      {
        onSuccess: () => toast.success(t('Notes updated')),
        onError: (error) => toast.error(getErrorMessage(error)),
      },
    )

  const deleteIssue = () =>
    remove.mutate(issueId, {
      onSuccess: () => {
        toast.success(t('Issue deleted'))
        setDeleting(false)
        void navigate({
          to: '/projects/$projectId/errors',
          params: { projectId },
        })
      },
      onError: (error) => toast.error(getErrorMessage(error)),
    })

  return (
    <div className="flex flex-col gap-6">
      <SettingsCard
        title={t('Notes')}
        description={t(
          'Notes for your team: what was found, or what is planned.',
        )}
        titleId="issue-notes-title"
        footer={
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={update.isPending || notes === issue.notes}
            onClick={saveNotes}
          >
            {t('Update')}
          </Button>
        }
      >
        <Textarea
          aria-labelledby="issue-notes-title"
          value={notes}
          onChange={(event) => setNotes(event.target.value)}
          maxLength={NOTES_MAX_LENGTH}
          rows={5}
        />
      </SettingsCard>

      <div className="rounded-xl border border-destructive/50 bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Delete issue')}
          </h3>
        </div>
        <div className="border-t border-destructive/20" />
        <div className="px-6 py-4">
          <p className="text-[13px] text-muted-foreground">
            {t(
              'Delete the issue and its status, assignee and notes. A new event of the same error opens it again.',
            )}
          </p>
        </div>
        <div className="px-6 py-4 border-t border-destructive/20 bg-destructive/5">
          <Button
            variant="destructive"
            size="sm"
            className="h-9 text-[13px]"
            disabled={remove.isPending}
            onClick={() => setDeleting(true)}
          >
            <Trash2 className="me-1.5 h-4 w-4" />
            {t('Delete issue')}
          </Button>
        </div>
      </div>

      <ConfirmActionDialog
        open={deleting}
        onOpenChange={setDeleting}
        title={t('Delete issue')}
        description={t(
          'Are you sure you want to delete this issue? This action cannot be undone.',
        )}
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={deleteIssue}
        isConfirming={remove.isPending}
      />
    </div>
  )
}

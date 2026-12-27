import { useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { aiKeys, useDeleteAIGenerations } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

type DeleteGenerationDialogProps = {
  projectId: string
  /** The generation to delete. The dialog is open while it is set. */
  generationId: string | null
  onOpenChange: (open: boolean) => void
  onDeleted?: (generationId: string) => void
}

/** Confirms and deletes one generation, from its row menu or its details. */
export function DeleteGenerationDialog({
  projectId,
  generationId,
  onOpenChange,
  onDeleted,
}: DeleteGenerationDialogProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const deleteMutation = useDeleteAIGenerations(projectId)

  const handleConfirm = () => {
    if (!generationId) return
    deleteMutation.mutate([generationId], {
      onSuccess: () => {
        // A link to it must not show what is cached of it.
        queryClient.removeQueries({
          queryKey: aiKeys.generation(projectId, generationId),
        })
        toast.success(t('Generation deleted'))
        onOpenChange(false)
        onDeleted?.(generationId)
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error) || t('Failed to delete generation'))
      },
    })
  }

  return (
    <ConfirmActionDialog
      open={generationId !== null}
      onOpenChange={onOpenChange}
      title={t('Delete generation')}
      description={t(
        'Are you sure you want to delete this generation? This action cannot be undone. A file it saved to Storage stays in its bucket.',
      )}
      confirmLabel={t('Delete')}
      confirmVariant="destructive"
      onConfirm={handleConfirm}
      isConfirming={deleteMutation.isPending}
      // Above the details drawer, which the dialog can open from.
      contentClassName="z-[130]"
      overlayClassName="z-[130]"
    />
  )
}

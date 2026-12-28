import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { useT } from '@/lib/i18n/translate'

interface DeleteProviderDialogProps {
  /** The provider to delete. The dialog is open while one is set. */
  provider: { $id: string; name: string } | null
  onOpenChange: (open: boolean) => void
  onConfirm: () => void
  isDeleting?: boolean
}

/** Confirms deleting a provider, and says what stops working with it. */
export function DeleteProviderDialog({
  provider,
  onOpenChange,
  onConfirm,
  isDeleting = false,
}: DeleteProviderDialogProps) {
  const t = useT()
  // One sentence, so a translation can put the name and the models where its
  // grammar wants them.
  const parts = t(
    'Are you sure you want to delete {name}? Generations that use {models} models will start to fail. This action cannot be undone.',
  ).split(/(\{name\}|\{models\})/)

  return (
    <ConfirmActionDialog
      open={!!provider}
      onOpenChange={onOpenChange}
      title={t('Delete provider')}
      description={
        <>
          {parts.map((part, index) =>
            part === '{name}' ? (
              <strong key={index}>
                {provider?.name || t('this provider')}
              </strong>
            ) : part === '{models}' ? (
              <code
                key={index}
                dir="ltr"
                className="font-mono text-[12px] text-foreground"
              >
                {provider?.$id}/…
              </code>
            ) : (
              part
            ),
          )}
        </>
      }
      confirmLabel={t('Delete')}
      confirmVariant="destructive"
      onConfirm={onConfirm}
      isConfirming={isDeleting}
    />
  )
}

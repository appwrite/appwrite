import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import type { ListingScreenshot } from '@/lib/distribution/listings'
import { useT } from '@/lib/i18n/translate'
import { useDeleteDistributionListingScreenshot } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

type DeleteScreenshotProps = {
  projectId: string
  appId: string
  listingId: string
  screenshot: ListingScreenshot | null
  onOpenChange: (open: boolean) => void
}

export function DeleteScreenshot({
  projectId,
  appId,
  listingId,
  screenshot,
  onOpenChange,
}: DeleteScreenshotProps) {
  const t = useT()
  const deleteScreenshot = useDeleteDistributionListingScreenshot(projectId)
  const [beforeId, afterId = ''] = t(
    'Delete screenshot {screenshot} from this listing? Releases that already copied the listing keep it. This action cannot be undone.',
  ).split('{screenshot}')

  const handleConfirm = async () => {
    if (!screenshot) return
    try {
      await deleteScreenshot.mutateAsync({
        appId,
        listingId,
        screenshotId: screenshot.$id,
      })
    } catch (error) {
      onOpenChange(false)
      toast.error(getErrorMessage(error, t('Failed to delete screenshot')))
      return
    }
    toast.success(t('Screenshot deleted'))
    onOpenChange(false)
  }

  return (
    <ConfirmActionDialog
      open={screenshot !== null}
      onOpenChange={onOpenChange}
      title="Delete screenshot"
      description={
        <>
          {beforeId}
          <strong className="font-mono" dir="ltr">
            {screenshot?.$id}
          </strong>
          {afterId}
        </>
      }
      confirmLabel="Delete"
      confirmVariant="destructive"
      onConfirm={() => void handleConfirm()}
      isConfirming={deleteScreenshot.isPending}
    />
  )
}

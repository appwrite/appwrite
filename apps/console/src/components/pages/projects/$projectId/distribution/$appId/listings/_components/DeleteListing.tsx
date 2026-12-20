import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { useT } from '@/lib/i18n/translate'
import { useDeleteDistributionListing } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { platformLabel } from '../../../_components/platform'

type DeleteListingProps = {
  projectId: string
  listing: Models.DistributionListing | null
  onOpenChange: (open: boolean) => void
  onDeleted?: () => void
}

export function DeleteListing({
  projectId,
  listing,
  onOpenChange,
  onDeleted,
}: DeleteListingProps) {
  const t = useT()
  const deleteListing = useDeleteDistributionListing(projectId)
  const [beforeName, afterName = ''] = t(
    'Delete the {listing} listing? Its text and screenshots are deleted with it. Releases that already copied it and text already in the stores stay. This action cannot be undone.',
  ).split('{listing}')

  const handleConfirm = async () => {
    if (!listing) return
    try {
      await deleteListing.mutateAsync({
        appId: listing.appId,
        listingId: listing.$id,
      })
    } catch (error) {
      onOpenChange(false)
      toast.error(getErrorMessage(error, t('Failed to delete listing')))
      return
    }
    toast.success(t('Listing deleted'))
    onOpenChange(false)
    onDeleted?.()
  }

  return (
    <ConfirmActionDialog
      open={listing !== null}
      onOpenChange={onOpenChange}
      title="Delete listing"
      description={
        <>
          {beforeName}
          <strong>
            {listing ? platformLabel(listing.platform) : null}{' '}
            <span dir="ltr">{listing?.locale}</span>
          </strong>
          {afterName}
        </>
      }
      confirmLabel="Delete"
      confirmVariant="destructive"
      onConfirm={() => void handleConfirm()}
      isConfirming={deleteListing.isPending}
    />
  )
}

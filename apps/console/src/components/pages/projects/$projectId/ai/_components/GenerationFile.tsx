import { Link } from '@tanstack/react-router'
import { Loader2 } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { StorageFilePreviewThumb } from '@/components/global/shared/StorageFilePreviewThumb'
import { Button } from '@/components/ui/button'
import { useFile } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { formatBytes } from '@/lib/utils/mock-data'

/**
 * The file an image, speech or video generation saved to Storage: a preview,
 * the IDs of its bucket and file, and the way to it in Storage. The file can
 * outlive the generation, and be deleted before it.
 */
export function GenerationFile({
  projectId,
  bucketId,
  fileId,
}: {
  projectId: string
  bucketId: string
  fileId: string
}) {
  const t = useT()
  const {
    data: file,
    isLoading,
    isError,
  } = useFile(projectId, bucketId, fileId)

  return (
    <div className="overflow-hidden rounded-lg border border-border bg-card">
      {isLoading ? (
        <div className="flex h-32 w-full items-center justify-center border-b border-border bg-muted/40">
          <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
        </div>
      ) : (
        <StorageFilePreviewThumb
          projectId={projectId}
          bucketId={bucketId}
          fileId={fileId}
          mimeType={file?.mimeType}
          name={file?.name}
          variant="grid"
        />
      )}
      <div className="space-y-3 p-3">
        {file ? (
          <div className="min-w-0">
            <p className="truncate text-[13px] font-medium text-foreground">
              {file.name}
            </p>
            <p className="text-[12px] text-muted-foreground">
              {file.mimeType} · {formatBytes(file.sizeOriginal)}
            </p>
          </div>
        ) : isError ? (
          <p className="text-[12px] text-muted-foreground">
            {t(
              'The file could not be loaded. It may have been deleted from Storage.',
            )}
          </p>
        ) : null}
        <div className="flex flex-wrap items-end gap-x-6 gap-y-3">
          <div className="min-w-0">
            <p className="mb-1 text-[12px] text-muted-foreground">
              {t('Bucket ID')}
            </p>
            <CopyableId id={bucketId} size="sm" />
          </div>
          <div className="min-w-0">
            <p className="mb-1 text-[12px] text-muted-foreground">
              {t('File ID')}
            </p>
            <CopyableId id={fileId} size="sm" />
          </div>
          <Button
            variant="outline"
            size="sm"
            className="ms-auto h-8 text-[13px]"
            asChild
          >
            <Link
              to="/projects/$projectId/storage/$bucketId"
              params={{ projectId, bucketId }}
              search={{ file: fileId }}
            >
              {t('Open in Storage')}
            </Link>
          </Button>
        </div>
      </div>
    </div>
  )
}

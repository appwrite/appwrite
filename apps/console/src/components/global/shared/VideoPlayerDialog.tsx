import { lazy, Suspense } from 'react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { cn } from '@/lib/utils'

const PublicVideoPlayer = lazy(() => import('./PublicVideoPlayer'))

/** A public Appwrite Video: the project it lives in and its ID. */
export type PublicVideo = {
  projectId: string
  /** The project's region (`fra`), for the regional host and its CDN. */
  region?: string
  videoId: string
  title: string
}

type VideoPlayerDialogProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  video: PublicVideo | null
}

/**
 * Plays a public Appwrite Video in the Appwrite player, framed like
 * `YoutubePlayerDialog`. The player loads only once the dialog opens.
 */
export function VideoPlayerDialog({
  open,
  onOpenChange,
  video,
}: VideoPlayerDialogProps) {
  const dialogTitle = video?.title.trim() || 'Video'

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton
        overlayClassName="z-[120] bg-black/80 backdrop-blur-md"
        className={cn(
          'z-[120] w-[min(92vw,960px)] max-w-none gap-0 overflow-visible rounded-2xl border border-border/80',
          'bg-card/95 p-3 shadow-2xl ring-1 ring-foreground/[0.06] backdrop-blur-xl sm:p-4 sm:max-w-[960px]',
          '[&_[data-slot=dialog-close]]:-top-3 [&_[data-slot=dialog-close]]:-end-3 sm:[&_[data-slot=dialog-close]]:-top-3.5 sm:[&_[data-slot=dialog-close]]:-end-3.5',
          '[&_[data-slot=dialog-close]]:z-20 [&_[data-slot=dialog-close]]:flex [&_[data-slot=dialog-close]]:size-9 [&_[data-slot=dialog-close]]:shrink-0',
          '[&_[data-slot=dialog-close]]:items-center [&_[data-slot=dialog-close]]:justify-center',
          '[&_[data-slot=dialog-close]]:rounded-full [&_[data-slot=dialog-close]]:border [&_[data-slot=dialog-close]]:border-border/80',
          '[&_[data-slot=dialog-close]]:bg-background [&_[data-slot=dialog-close]]:opacity-100',
          '[&_[data-slot=dialog-close]]:shadow-md [&_[data-slot=dialog-close]]:backdrop-blur-sm',
          '[&_[data-slot=dialog-close]:hover]:bg-background',
          '[&_[data-slot=dialog-close]_svg]:size-4',
        )}
      >
        <DialogTitle className="sr-only">{dialogTitle}</DialogTitle>

        <div className="relative aspect-video w-full max-h-[min(75dvh,calc(92vw*9/16))] overflow-hidden rounded-xl border border-border/70 bg-black">
          {open && video ? (
            <Suspense fallback={null}>
              <PublicVideoPlayer
                key={video.videoId}
                projectId={video.projectId}
                region={video.region}
                videoId={video.videoId}
                title={dialogTitle}
              />
            </Suspense>
          ) : null}
        </div>
      </DialogContent>
    </Dialog>
  )
}

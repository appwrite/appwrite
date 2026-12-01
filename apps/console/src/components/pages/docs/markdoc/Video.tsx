import { Play } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { VideoPlayerDialog } from '@/components/global/shared/VideoPlayerDialog'

type VideoProps = {
  src?: string
  title?: string
  autoplay?: boolean
  /** An Appwrite Video instead of a file: the project it lives in. */
  project?: string
  /** An Appwrite Video: its project's region (`fra`). */
  region?: string
  /** An Appwrite Video instead of a file: its ID. */
  id?: string
  /** Poster for an Appwrite Video. */
  thumbnail?: string
}

/**
 * Markdoc `video` tag. A file (`src`) plays in place; an Appwrite Video
 * (`project` and `id`) opens in the Appwrite player.
 */
export function Video({
  src,
  title,
  autoplay,
  project,
  region,
  id,
  thumbnail,
}: VideoProps) {
  if (project && id) {
    return (
      <AppwriteVideo
        projectId={project}
        region={region}
        videoId={id}
        title={title}
        thumbnail={thumbnail}
      />
    )
  }
  return <VideoFile src={src} title={title} autoplay={autoplay} />
}

/** A public Appwrite Video: a card that opens it in the Appwrite player. */
function AppwriteVideo({
  projectId,
  region,
  videoId,
  title,
  thumbnail,
}: {
  projectId: string
  region?: string
  videoId: string
  title?: string
  thumbnail?: string
}) {
  const [open, setOpen] = useState(false)
  const videoTitle = title?.trim() || 'Video'

  return (
    <div className="not-prose my-8">
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="group relative block w-full cursor-pointer overflow-hidden rounded-xl border border-border bg-muted/25 text-start"
        aria-label={`Play ${videoTitle}`}
      >
        <div className="relative aspect-video w-full">
          {thumbnail?.trim() ? (
            <img
              src={thumbnail.trim()}
              alt=""
              loading="lazy"
              decoding="async"
              className="size-full object-cover"
            />
          ) : (
            <div className="size-full bg-muted/40" />
          )}
          <span className="absolute start-1/2 top-1/2 flex size-11 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-white/20 bg-white/10 text-foreground shadow-sm backdrop-blur-md transition-transform duration-150 group-hover:scale-105 group-active:scale-95">
            <Play className="ms-0.5 size-4 fill-current" aria-hidden />
          </span>
        </div>
      </button>
      <VideoPlayerDialog
        open={open}
        onOpenChange={setOpen}
        video={{ projectId, region, videoId, title: videoTitle }}
      />
    </div>
  )
}

/**
 * A video file. With `autoplay`, the clip plays muted on a loop like an
 * animated image, but only while it is on screen: the copy inside the hidden
 * `only_dark` or `only_light` wrapper never intersects, so it never plays.
 */
function VideoFile({
  src,
  title,
  autoplay,
}: Pick<VideoProps, 'src' | 'title' | 'autoplay'>) {
  const ref = useRef<HTMLVideoElement>(null)

  useEffect(() => {
    const video = ref.current
    if (!autoplay || !video || typeof IntersectionObserver === 'undefined') {
      return
    }
    const observer = new IntersectionObserver(([entry]) => {
      if (entry?.isIntersecting) {
        video.muted = true
        void video.play().catch(() => {})
      } else {
        video.pause()
      }
    })
    observer.observe(video)
    return () => observer.disconnect()
  }, [autoplay, src])

  return (
    <div className="not-prose my-6 overflow-hidden rounded-xl border border-border">
      {autoplay ? (
        <video
          ref={ref}
          src={src}
          className="w-full"
          title={title}
          aria-label={title}
          preload="metadata"
          loop
          muted
          playsInline
        />
      ) : (
        <video src={src} controls className="w-full" title={title} />
      )}
    </div>
  )
}

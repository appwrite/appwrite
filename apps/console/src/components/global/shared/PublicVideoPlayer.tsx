import { Loader2 } from 'lucide-react'
import { useLongWait } from '@/hooks/use-long-wait'
import { VideoStreamPlayer } from '@/components/pages/projects/$projectId/videos/_components/player/VideoStreamPlayer'
import { usePublicHlsPlayback } from '@/lib/react-query/hooks/videos'
import { useT } from '@/lib/i18n/translate'

/**
 * A public Appwrite Video in the Appwrite player: streamed from its public HLS
 * playlist as any visitor would, and playing as soon as it can. Loaded on
 * demand (the Init films, videos in blog posts and docs, the Videos product
 * page), so pages carry none of the player until asked.
 */
export default function PublicVideoPlayer({
  projectId,
  videoId,
  title,
  autoPlay = true,
  muted,
  loop,
  inline = false,
}: {
  projectId: string
  videoId: string
  title: string
  autoPlay?: boolean
  muted?: boolean
  loop?: boolean
  /**
   * Plays inside a page rather than a dialog: keyboard shortcuts only while
   * focus is in the player, so the page keeps its own keys.
   */
  inline?: boolean
}) {
  const t = useT()
  const { data, isLoading } = usePublicHlsPlayback(projectId, videoId)
  const loadingLong = useLongWait(isLoading)

  if (!data) {
    return (
      <div className="flex size-full items-center justify-center bg-black text-[13px] text-white/60">
        {isLoading ? (
          loadingLong ? (
            <Loader2
              className="size-7 animate-spin"
              aria-label={t('Loading video')}
            />
          ) : null
        ) : (
          <p>{t("This video isn't ready to play yet.")}</p>
        )}
      </div>
    )
  }

  return (
    <VideoStreamPlayer
      key={videoId}
      projectId={projectId}
      video={{ ...data.video, name: title }}
      renditions={data.renditions}
      layout="embed"
      autoPlay={autoPlay}
      muted={muted}
      loop={loop}
      shortcuts={inline ? 'player' : undefined}
    />
  )
}

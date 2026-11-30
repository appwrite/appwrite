import { Loader2 } from 'lucide-react'
import { useLongWait } from '@/hooks/use-long-wait'
import { VideoStreamPlayer } from '@/components/pages/projects/$projectId/videos/_components/player/VideoStreamPlayer'
import { usePublicManifestPlayback } from '@/lib/react-query/hooks/videos'

/**
 * A public Appwrite Video in the Appwrite player: streamed from its public
 * master manifest as any visitor would, and playing as soon as it can. Loaded on
 * demand (the Init films, videos in blog posts and docs), so pages carry none
 * of the player until asked.
 */
export default function PublicVideoPlayer({
  projectId,
  videoId,
  title,
}: {
  projectId: string
  videoId: string
  title: string
}) {
  const { data, isLoading } = usePublicManifestPlayback(projectId, videoId)
  const loadingLong = useLongWait(isLoading)

  if (!data) {
    return (
      <div className="flex size-full items-center justify-center bg-black text-[13px] text-white/60">
        {isLoading ? (
          loadingLong ? (
            <Loader2
              className="size-7 animate-spin"
              aria-label="Loading video"
            />
          ) : null
        ) : (
          <p>This video isn&apos;t ready to play yet.</p>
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
      autoPlay
    />
  )
}

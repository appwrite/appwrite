import { VideoOutput, VideoProtection, type Models } from '@appwrite.io/console'
import { useEffect, useState } from 'react'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { ConfirmNameDialog } from '@/components/global/shared/ConfirmNameDialog'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  useDeleteVideo,
  useProjectVideo,
  useUpdateVideo,
  useUpdateVideoPermissions,
  useUpdateVideoProtection,
  useVideoRenditions,
} from '@/lib/react-query/hooks'
import { describeVideoDrmError } from '@/lib/videos/drm-errors'
import { isVideoProtected } from '@/lib/videos/drm'
import { ProtectionField } from '../../_components/ProtectionField'
import { useProtectedOutputs } from '../../_components/useProtectedOutputs'
import { isVideoPublic, withPublicPlayback } from '@/lib/videos/public-playback'
import { PermissionsEditor } from '../../../auth/PermissionsEditor'
import { Switch } from '@/components/ui/switch'
import { VideoPage, VideoSectionCard } from '../../_components/VideoPage'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

type ViewProps = {
  initialData?: { video: Models.Video }
}

export function View({ initialData }: ViewProps = {}) {
  const t = useT()
  const { projectId, videoId } = useParams({ strict: false }) as {
    projectId: string
    videoId: string
  }
  const { data: videoFromHook } = useProjectVideo(projectId, videoId)
  const video = videoFromHook ?? initialData?.video

  if (!video) return null

  return (
    <VideoPage title={t('Settings')}>
      <NameCard projectId={projectId} video={video} />
      <AccessCard projectId={projectId} video={video} />
      <ProtectionCard projectId={projectId} video={video} />
      <SourceCard projectId={projectId} video={video} />
      <DeleteCard projectId={projectId} video={video} />
    </VideoPage>
  )
}

function NameCard({
  projectId,
  video,
}: {
  projectId: string
  video: Models.Video
}) {
  const t = useT()
  const [name, setName] = useState(video.name)
  const updateMutation = useUpdateVideo(projectId, video.$id)

  useEffect(() => {
    setName(video.name)
  }, [video.name])

  const trimmed = name.trim()
  const changed = trimmed.length > 0 && trimmed !== video.name

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    if (!changed) return
    updateMutation.mutate(trimmed, {
      onSuccess: () => toast.success(t('Video name updated')),
      onError: (error) =>
        toast.error(getErrorMessage(error) || t('Failed to update video')),
    })
  }

  return (
    <form
      onSubmit={handleSubmit}
      className="rounded-xl border border-border bg-card/50 overflow-hidden"
    >
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Name')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t('Shown in the Console and returned by the API.')}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <Input
          value={name}
          maxLength={128}
          onChange={(e) => setName(e.target.value)}
          className="h-9 max-w-md text-[13px]"
          aria-label={t('Name')}
        />
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          type="submit"
          size="sm"
          className="h-9 text-[13px]"
          disabled={!changed || updateMutation.isPending}
        >
          {t('Update')}
        </Button>
      </div>
    </form>
  )
}

function AccessCard({
  projectId,
  video,
}: {
  projectId: string
  video: Models.Video
}) {
  const t = useT()
  const mutation = useUpdateVideoPermissions(projectId, video)
  const isPublic = isVideoPublic(video)
  const [draft, setDraft] = useState(video.$permissions)

  useEffect(() => {
    setDraft(video.$permissions)
  }, [video.$permissions])

  const changed =
    draft.length !== video.$permissions.length ||
    draft.some((permission) => !video.$permissions.includes(permission))

  const save = (permissions: string[], success: string) =>
    mutation.mutate(permissions, {
      onSuccess: () => toast.success(success),
      onError: (error) =>
        toast.error(getErrorMessage(error) || t('Failed to update video')),
    })

  return (
    <section
      id="access"
      className="scroll-mt-4 overflow-hidden rounded-xl border border-border bg-card/50"
    >
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Access')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            "The video's own permissions decide who can watch it: its stream, captions, thumbnails and timeline. Permissions on the source file don't apply. Project members and API keys always have full access.",
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="flex items-start justify-between gap-6 px-6 py-4">
        <div className="min-w-0">
          <p className="text-[13px] font-medium text-foreground">
            {t('Public playback')}
          </p>
          <p className="mt-1 text-[13px] text-muted-foreground">
            {isPublic
              ? t(
                  'Anyone can watch, including visitors on the player page and in embeds. Turning this on adds read access for Any.',
                )
              : t(
                  'Visitors get an error on the player page and in embeds. Turning this on adds read access for Any.',
                )}
          </p>
        </div>
        <Switch
          checked={isPublic}
          disabled={mutation.isPending}
          aria-label={t('Public playback')}
          onCheckedChange={(enabled) =>
            save(
              withPublicPlayback(video.$permissions, enabled),
              enabled ? t('Video is now public') : t('Video is now private'),
            )
          }
        />
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <p className="text-[13px] font-medium text-foreground">
          {t('Permissions')}
        </p>
        <p className="mt-1 mb-4 text-[13px] text-muted-foreground">
          {t(
            'Read lets a role watch the video. Users, teams and labels need a session for this project, so they can watch in your app but not on the player page. Update and delete let a role rename or delete the video with a client SDK.',
          )}
        </p>
        <PermissionsEditor
          permissions={draft}
          onPermissionsChange={setDraft}
          withCreate={false}
          projectId={projectId}
        />
      </div>
      <div className="border-t border-border bg-muted/30 px-6 py-4">
        <Button
          type="button"
          size="sm"
          className="h-9 text-[13px]"
          disabled={!changed || mutation.isPending}
          onClick={() => save(draft, t('Permissions updated'))}
        >
          {t('Update')}
        </Button>
      </div>
    </section>
  )
}

/**
 * DRM protection. It is fixed while the video has renditions: they were
 * encrypted (or not) when they were made, so they have to be deleted first.
 */
function ProtectionCard({
  projectId,
  video,
}: {
  projectId: string
  video: Models.Video
}) {
  const t = useT()
  const current = isVideoProtected(video)
    ? VideoProtection.Drm
    : VideoProtection.None
  const [protection, setProtection] = useState<VideoProtection>(current)
  const updateMutation = useUpdateVideoProtection(projectId, video.$id)
  const { data: renditionsData } = useVideoRenditions(projectId, video.$id)
  const renditionCount = renditionsData?.renditions?.length ?? 0
  const locked = renditionCount > 0
  const protectedOutputs = useProtectedOutputs(
    projectId,
    protection === VideoProtection.Drm,
  )
  // Neither protected output can be licensed: warn before the first rendition fails.
  const unlicensed =
    protection === VideoProtection.Drm &&
    protectedOutputs.issueFor(VideoOutput.Cmaf) === 'unlicensed' &&
    protectedOutputs.issueFor(VideoOutput.Dash) === 'unlicensed'

  useEffect(() => {
    setProtection(current)
  }, [current])

  const changed = protection !== current

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    if (!changed || locked) return
    updateMutation.mutate(protection, {
      onSuccess: () =>
        toast.success(
          protection === VideoProtection.Drm
            ? t('Video protected with DRM')
            : t('DRM protection turned off'),
        ),
      onError: (error) => {
        const described = describeVideoDrmError(error)
        toast.error(
          described
            ? t(described.message)
            : getErrorMessage(error) || t('Failed to update video'),
        )
      },
    })
  }

  return (
    <form
      id="protection"
      onSubmit={handleSubmit}
      className="rounded-xl border border-border bg-card/50 overflow-hidden"
    >
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Protection')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            'Protected videos are encrypted when renditions are made, and play only with a license from one of your DRM providers.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-3">
        <ProtectionField
          projectId={projectId}
          value={protection}
          onValueChange={setProtection}
          issue={unlicensed ? 'unlicensed' : null}
          disabled={locked || updateMutation.isPending}
        />
        {locked ? (
          <p className="text-[12px] text-muted-foreground">
            {t(
              "Protection can't change while this video has renditions. Delete its renditions first, then change the protection and create them again.",
            )}{' '}
            <Link
              to="/projects/$projectId/videos/$videoId/renditions"
              params={{ projectId, videoId: video.$id }}
              className="text-foreground underline underline-offset-2"
            >
              {t('Open renditions')}
            </Link>
          </p>
        ) : changed && protection === VideoProtection.None ? (
          <p className="text-[12px] text-muted-foreground">
            {t(
              'Turning protection off deletes the encryption keys of this video.',
            )}
          </p>
        ) : null}
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          type="submit"
          size="sm"
          className="h-9 text-[13px]"
          disabled={!changed || locked || updateMutation.isPending}
        >
          {t('Update')}
        </Button>
      </div>
    </form>
  )
}

function SourceCard({
  projectId,
  video,
}: {
  projectId: string
  video: Models.Video
}) {
  const t = useT()
  return (
    <VideoSectionCard
      title={t('Source')}
      term="source"
      description={t(
        'The Storage file this video was created from. Deleting the video keeps the file.',
      )}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="min-w-0 space-y-1">
          <p className="text-[12px] text-muted-foreground">{t('Bucket')}</p>
          <Link
            to="/projects/$projectId/storage/$bucketId"
            params={{ projectId, bucketId: video.bucketId }}
            className="block truncate font-mono text-[13px] text-foreground hover:underline"
          >
            {video.bucketId}
          </Link>
        </div>
        <div className="min-w-0 space-y-1">
          <p className="text-[12px] text-muted-foreground">{t('File')}</p>
          <Link
            to="/projects/$projectId/storage/$bucketId"
            params={{ projectId, bucketId: video.bucketId }}
            search={{ file: video.fileId }}
            className="block truncate font-mono text-[13px] text-foreground hover:underline"
          >
            {video.fileId}
          </Link>
        </div>
      </div>
    </VideoSectionCard>
  )
}

function DeleteCard({
  projectId,
  video,
}: {
  projectId: string
  video: Models.Video
}) {
  const t = useT()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)
  const deleteMutation = useDeleteVideo(projectId)

  const handleDelete = () => {
    deleteMutation.mutate(video.$id, {
      onSuccess: async () => {
        toast.success(t('Video deleted'))
        setOpen(false)
        await navigate({
          to: '/projects/$projectId/videos',
          params: { projectId },
        })
      },
      onError: (error) =>
        toast.error(getErrorMessage(error) || t('Failed to delete video')),
    })
  }

  return (
    <div className="rounded-xl border border-destructive/50 bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Delete video')}
        </h3>
      </div>
      <div className="border-t border-destructive/20" />
      <div className="px-6 py-4">
        <p className="text-[13px] text-muted-foreground">
          {t(
            'Permanently delete this video with its renditions, subtitles, and previews. The source file in Storage is kept.',
          )}
        </p>
        <div className="mt-4 flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-muted">
            <Trash2 className="h-5 w-5 text-muted-foreground" />
          </div>
          <div className="min-w-0 flex-1">
            <p className="truncate text-[14px] font-medium text-foreground">
              {video.name || t('Untitled video')}
            </p>
            <p className="text-[12px] text-muted-foreground">{video.$id}</p>
          </div>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-destructive/20 bg-destructive/5">
        <Button
          variant="destructive"
          size="sm"
          className="h-9 text-[13px]"
          disabled={deleteMutation.isPending}
          onClick={() => setOpen(true)}
        >
          {t('Delete video')}
        </Button>
      </div>
      <ConfirmNameDialog
        open={open}
        onOpenChange={setOpen}
        title={t('Delete video')}
        description={
          <>
            {t('Are you sure you want to delete')}{' '}
            <span className="font-medium text-foreground">
              {video.name || t('this video')}
            </span>
            ? {t('This action cannot be undone.')}
          </>
        }
        confirmValue={video.name?.trim() || video.$id}
        confirmPlaceholder={t('Enter video name')}
        onConfirm={handleDelete}
        isConfirming={deleteMutation.isPending}
      />
    </div>
  )
}

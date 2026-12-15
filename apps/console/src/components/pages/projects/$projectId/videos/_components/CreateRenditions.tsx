import { useEventCallback } from '@/hooks/use-event-callback'
import { VideoOutput, type Models } from '@appwrite.io/console'
import { useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import {
  useCreateVideoRenditions,
  useVideoCodecs,
  useVideoProfiles,
  useVideoRenditions,
  videoProfileSupportsOutput,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  getDefaultProfileSelection,
  OutputFormatField,
  ProfilePicker,
  sortProfilesByPixels,
} from './RenditionOptions'

type CreateRenditionsProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  video: Models.Video
}

export function CreateRenditions({
  open,
  onOpenChange,
  projectId,
  video,
}: CreateRenditionsProps) {
  const t = useT()
  const [output, setOutput] = useState<VideoOutput>(VideoOutput.Cmaf)
  const [selected, setSelected] = useState<Set<string>>(new Set())
  const { data: profilesData, isLoading: profilesLoading } =
    useVideoProfiles(projectId)
  const { data: codecs } = useVideoCodecs(projectId)
  const { data: renditionsData } = useVideoRenditions(projectId, video.$id)
  const createMutation = useCreateVideoRenditions(projectId, video.$id)

  // A codec can only be packaged as some outputs (VP9 is DASH only).
  const profiles = useMemo(
    () =>
      sortProfilesByPixels(
        (profilesData?.profiles ?? []).filter((profile) =>
          videoProfileSupportsOutput(profile, output, codecs),
        ),
      ),
    [profilesData?.profiles, output, codecs],
  )

  const existingProfileIds = useMemo(
    () =>
      new Set(
        (renditionsData?.renditions ?? [])
          .filter((rendition) => rendition.output === output)
          .map((rendition) => rendition.profileId),
      ),
    [renditionsData?.renditions, output],
  )

  const source = { width: video.width, height: video.height }

  useEffect(() => {
    if (open) return
    setOutput(VideoOutput.Cmaf)
  }, [open])

  const selectDefaults = useEventCallback(() => {
    setSelected(
      getDefaultProfileSelection(profiles, source, existingProfileIds),
    )
  })
  useEffect(() => {
    if (open) selectDefaults()
  }, [open, output, profiles.length, selectDefaults])

  const handleSubmit = () => {
    if (selected.size === 0) return
    createMutation.mutate(
      { profileIds: Array.from(selected), output },
      {
        onSuccess: ({ created, failed }) => {
          if (failed > 0) {
            toast.warning(
              `${created} ${t('renditions queued')}, ${failed} ${t('failed')}`,
            )
          } else {
            toast.success(
              created === 1
                ? t('Rendition queued')
                : `${created} ${t('renditions queued')}`,
            )
          }
          onOpenChange(false)
        },
        onError: (error) => {
          toast.error(
            getErrorMessage(error) || t('Failed to create renditions'),
          )
        },
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-xl p-0 max-h-[90dvh] overflow-y-auto">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Create renditions')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'Encode the source into one rendition per profile. Progress updates live while the worker encodes.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-5 px-6 pb-6 pt-5">
          <OutputFormatField
            key={open ? 'open' : 'closed'}
            value={output}
            onValueChange={setOutput}
          />
          <ProfilePicker
            projectId={projectId}
            profiles={profiles}
            loading={profilesLoading}
            selected={selected}
            onSelectedChange={setSelected}
            existingProfileIds={existingProfileIds}
            source={source}
          />
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:items-center">
          <span className="text-[12px] text-muted-foreground sm:me-auto">
            {selected.size} {t('selected')}
          </span>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={createMutation.isPending}
          >
            {t('Cancel')}
          </Button>
          <Button
            onClick={handleSubmit}
            disabled={selected.size === 0 || createMutation.isPending}
          >
            {t('Create')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

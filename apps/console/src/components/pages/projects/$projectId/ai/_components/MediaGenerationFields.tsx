import { useEffect, useId, useMemo } from 'react'
import { Link } from '@tanstack/react-router'
import type {
  AIImageQuality,
  AISpeechFormat,
  AIVideoAspectRatio,
  AIVideoResolution,
} from '@appwrite.io/console'
import { SearchableSelect } from '@/components/global/shared/SearchableSelect'
import { Textarea } from '@/components/ui/textarea'
import {
  AI_IMAGE_QUALITIES,
  AI_IMAGE_SIZE_SUGGESTIONS,
  AI_PARAM_LIMITS,
  AI_SPEECH_FORMATS,
  AI_SPEECH_VOICE_SUGGESTIONS,
  AI_VIDEO_ASPECT_RATIOS,
  AI_VIDEO_RESOLUTIONS,
} from '@/lib/ai/generations'
import { formatParamError } from '@/lib/ai/param-validation'
import { useProjectBuckets } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import type {
  CreateGenerationErrors,
  CreateGenerationFormState,
} from './create-generation-form'
import {
  EnumSelect,
  FormField,
  NumberParamInput,
  SuggestionInput,
  SwitchRow,
} from './GenerationFormFields'
import { GenerationNote } from './GenerationNotices'

type MediaFieldsProps = {
  projectId: string
  state: CreateGenerationFormState
  onChange: (patch: Partial<CreateGenerationFormState>) => void
  errors: CreateGenerationErrors
  disabled: boolean
}

/** The Storage bucket the file is saved to. The API requires one. */
function BucketField({
  projectId,
  value,
  onChange,
  disabled,
}: {
  projectId: string
  value: string
  onChange: (bucketId: string) => void
  disabled: boolean
}) {
  const t = useT()
  const id = useId()
  const { buckets, isLoading } = useProjectBuckets(projectId, 0, 100)
  const items = useMemo(
    () =>
      buckets.map((bucket) => ({
        value: bucket.$id,
        label: bucket.name,
        description: bucket.$id,
        inlineDescription: true,
      })),
    [buckets],
  )

  // With one bucket there is nothing to choose.
  const onlyBucketId = buckets.length === 1 ? buckets[0].$id : null
  useEffect(() => {
    if (!value && onlyBucketId) onChange(onlyBucketId)
  }, [value, onlyBucketId, onChange])

  return (
    <FormField
      id={id}
      label={t('Save to bucket')}
      hint={t(
        "The file is saved to this Storage bucket. The bucket's rules apply, such as its allowed file extensions and maximum file size.",
      )}
    >
      {!isLoading && buckets.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">
          {t('This project has no buckets yet.')}{' '}
          <Link
            to="/projects/$projectId/storage"
            params={{ projectId }}
            className="text-foreground underline-offset-4 hover:underline"
          >
            {t('Create a bucket in Storage')}
          </Link>
        </p>
      ) : (
        <SearchableSelect
          id={id}
          value={value}
          onValueChange={onChange}
          items={items}
          placeholder={t('Select a bucket')}
          searchPlaceholder={t('Search buckets')}
          emptyMessage={t('No buckets found')}
          disabled={disabled || isLoading}
          triggerClassName="w-full"
          listClassName="min-h-0"
        />
      )}
    </FormField>
  )
}

function AsyncSwitch({
  state,
  onChange,
  disabled,
}: Pick<MediaFieldsProps, 'state' | 'onChange' | 'disabled'>) {
  const t = useT()
  const id = useId()
  return (
    <div className="border-t border-border pt-4">
      <SwitchRow
        id={id}
        label={t('Run in the background')}
        description={t(
          'The request returns right away and the generation finishes in the background. The file is saved when the generation completes.',
        )}
        checked={state.async}
        onCheckedChange={(checked) => onChange({ async: checked })}
        disabled={disabled}
      />
    </div>
  )
}

export function ImageGenerationFields({
  projectId,
  state,
  onChange,
  disabled,
}: MediaFieldsProps) {
  const t = useT()
  const id = useId()
  return (
    <>
      <FormField id={`${id}-prompt`} label={t('Prompt')}>
        <Textarea
          id={`${id}-prompt`}
          value={state.prompt}
          disabled={disabled}
          onChange={(event) => onChange({ prompt: event.target.value })}
          maxLength={AI_PARAM_LIMITS.prompt.maxLength}
          placeholder={t('Describe the image to make')}
          className="min-h-[100px] resize-y text-[13px]"
          rows={4}
        />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField id={`${id}-size`} label={t('Size')} optional>
          <SuggestionInput
            id={`${id}-size`}
            value={state.size}
            onChange={(size) => onChange({ size })}
            suggestions={AI_IMAGE_SIZE_SUGGESTIONS}
            maxLength={AI_PARAM_LIMITS.size.maxLength}
            placeholder="1024x1024"
            disabled={disabled}
          />
        </FormField>
        <FormField id={`${id}-quality`} label={t('Quality')} optional>
          <EnumSelect
            id={`${id}-quality`}
            value={state.quality}
            onChange={(quality) =>
              onChange({ quality: quality as AIImageQuality | '' })
            }
            options={AI_IMAGE_QUALITIES}
            disabled={disabled}
          />
        </FormField>
      </div>
      <BucketField
        projectId={projectId}
        value={state.bucketId}
        onChange={(bucketId) => onChange({ bucketId })}
        disabled={disabled}
      />
      <AsyncSwitch state={state} onChange={onChange} disabled={disabled} />
    </>
  )
}

export function SpeechGenerationFields({
  projectId,
  state,
  onChange,
  errors,
  disabled,
}: MediaFieldsProps) {
  const t = useT()
  const id = useId()
  return (
    <>
      <FormField id={`${id}-text`} label={t('Text')}>
        <Textarea
          id={`${id}-text`}
          value={state.text}
          disabled={disabled}
          onChange={(event) => onChange({ text: event.target.value })}
          maxLength={AI_PARAM_LIMITS.text.maxLength}
          placeholder={t('What to say')}
          className="min-h-[100px] resize-y text-[13px]"
          rows={4}
        />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-3">
        <FormField id={`${id}-voice`} label={t('Voice')}>
          <SuggestionInput
            id={`${id}-voice`}
            value={state.voice}
            onChange={(voice) => onChange({ voice })}
            suggestions={AI_SPEECH_VOICE_SUGGESTIONS}
            maxLength={AI_PARAM_LIMITS.voice.maxLength}
            placeholder="coral"
            disabled={disabled}
          />
        </FormField>
        <FormField id={`${id}-format`} label={t('Format')}>
          <EnumSelect
            id={`${id}-format`}
            value={state.format}
            onChange={(format) =>
              onChange({ format: format as AISpeechFormat })
            }
            options={AI_SPEECH_FORMATS}
            allowDefault={false}
            disabled={disabled}
          />
        </FormField>
        <FormField
          id={`${id}-speed`}
          label={t('Speed')}
          optional
          error={errors.speed ? formatParamError(errors.speed, t) : null}
        >
          <NumberParamInput
            id={`${id}-speed`}
            value={state.speed}
            onChange={(speed) => onChange({ speed })}
            {...AI_PARAM_LIMITS.speed}
            invalid={!!errors.speed}
            disabled={disabled}
          />
        </FormField>
      </div>
      <FormField id={`${id}-instructions`} label={t('Instructions')} optional>
        <Textarea
          id={`${id}-instructions`}
          value={state.instructions}
          disabled={disabled}
          onChange={(event) => onChange({ instructions: event.target.value })}
          maxLength={AI_PARAM_LIMITS.instructions.maxLength}
          placeholder={t('How to speak, such as the tone or the accent')}
          className="min-h-[60px] resize-y text-[13px]"
          rows={2}
        />
      </FormField>
      <BucketField
        projectId={projectId}
        value={state.bucketId}
        onChange={(bucketId) => onChange({ bucketId })}
        disabled={disabled}
      />
      <AsyncSwitch state={state} onChange={onChange} disabled={disabled} />
    </>
  )
}

export function VideoGenerationFields({
  projectId,
  state,
  onChange,
  errors,
  disabled,
}: MediaFieldsProps) {
  const t = useT()
  const id = useId()
  return (
    <>
      <FormField id={`${id}-prompt`} label={t('Prompt')}>
        <Textarea
          id={`${id}-prompt`}
          value={state.prompt}
          disabled={disabled}
          onChange={(event) => onChange({ prompt: event.target.value })}
          maxLength={AI_PARAM_LIMITS.prompt.maxLength}
          placeholder={t('Describe the video to make')}
          className="min-h-[100px] resize-y text-[13px]"
          rows={4}
        />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-3">
        <FormField
          id={`${id}-seconds`}
          label={t('Length in seconds')}
          optional
          error={errors.seconds ? formatParamError(errors.seconds, t) : null}
        >
          <NumberParamInput
            id={`${id}-seconds`}
            value={state.seconds}
            onChange={(seconds) => onChange({ seconds })}
            {...AI_PARAM_LIMITS.seconds}
            invalid={!!errors.seconds}
            disabled={disabled}
          />
        </FormField>
        <FormField id={`${id}-resolution`} label={t('Resolution')} optional>
          <EnumSelect
            id={`${id}-resolution`}
            value={state.resolution}
            onChange={(resolution) =>
              onChange({ resolution: resolution as AIVideoResolution | '' })
            }
            options={AI_VIDEO_RESOLUTIONS}
            disabled={disabled}
          />
        </FormField>
        <FormField id={`${id}-aspect-ratio`} label={t('Aspect ratio')} optional>
          <EnumSelect
            id={`${id}-aspect-ratio`}
            value={state.aspectRatio}
            onChange={(aspectRatio) =>
              onChange({ aspectRatio: aspectRatio as AIVideoAspectRatio | '' })
            }
            options={AI_VIDEO_ASPECT_RATIOS}
            disabled={disabled}
          />
        </FormField>
      </div>
      <BucketField
        projectId={projectId}
        value={state.bucketId}
        onChange={(bucketId) => onChange({ bucketId })}
        disabled={disabled}
      />
      <GenerationNote>
        {t(
          'Videos always run in the background. The file is saved to the bucket when the generation completes.',
        )}
      </GenerationNote>
    </>
  )
}

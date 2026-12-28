import { useId, useState } from 'react'
import { Image, Paperclip, X } from 'lucide-react'
import { toast } from 'sonner'
import {
  StorageFileExplorerDialog,
  type StorageFileSelection,
} from '@/components/global/shared/StorageFileExplorerDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { formatParamError } from '@/lib/ai/param-validation'
import {
  MESSAGE_IMAGE_ACCEPT,
  MESSAGE_IMAGE_MAX_BYTES,
} from '@/lib/ai/message-image'
import { fetchFile } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  areMessageDraftsEmpty,
  getMessageDrafts,
  getStreamBlocker,
  type CreateGenerationErrors,
  type CreateGenerationFormState,
} from './create-generation-form'
import { FormField, SwitchRow } from './GenerationFormFields'
import { MessagesEditor } from './MessagesEditor'

/**
 * The fields of a text generation: the messages, simple (a prompt and one
 * message with an image) or advanced (every message the API takes), and how
 * it runs.
 */
export function TextGenerationFields({
  projectId,
  state,
  onChange,
  errors,
  disabled,
}: {
  projectId: string
  state: CreateGenerationFormState
  onChange: (patch: Partial<CreateGenerationFormState>) => void
  errors: CreateGenerationErrors
  disabled: boolean
}) {
  const t = useT()
  const id = useId()
  const [explorerOpen, setExplorerOpen] = useState(false)

  const attachImage = async (selection: StorageFileSelection) => {
    try {
      const file = await fetchFile(
        projectId,
        selection.bucketId,
        selection.fileId,
      )
      if (file.sizeOriginal > MESSAGE_IMAGE_MAX_BYTES) {
        toast.error(t('The image is larger than 5 MB.'))
        return
      }
      onChange({
        image: {
          bucketId: selection.bucketId,
          fileId: selection.fileId,
          name: file.name,
          mimeType: file.mimeType,
        },
      })
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const streamBlocker = getStreamBlocker(state)
  const streamBlockedTooltip =
    streamBlocker === 'async'
      ? t('A generation that runs in the background is not streamed.')
      : streamBlocker === 'maxRepairs'
        ? t('An answer with JSON repairs is not streamed.')
        : null

  const setMode = (mode: string) => {
    if (mode === 'simple') onChange({ messageMode: 'simple' })
    if (mode !== 'advanced') return
    // Goes on from what the simple mode holds, unless messages were typed.
    onChange({
      messageMode: 'advanced',
      ...(areMessageDraftsEmpty(state.messages)
        ? { messages: getMessageDrafts(state) }
        : {}),
    })
  }

  return (
    <>
      <ToggleGroup
        type="single"
        variant="outline"
        value={state.messageMode}
        onValueChange={setMode}
        disabled={disabled}
        className="h-8 gap-0"
        aria-label={t('Messages')}
      >
        <ToggleGroupItem
          value="simple"
          className="h-8 !rounded-none !rounded-s-md px-3 text-[13px] shadow-none"
        >
          {t('Simple')}
        </ToggleGroupItem>
        <ToggleGroupItem
          value="advanced"
          className="h-8 !rounded-none !rounded-e-md !border-s-0 px-3 text-[13px] shadow-none"
        >
          {t('Advanced')}
        </ToggleGroupItem>
      </ToggleGroup>

      {state.messageMode === 'advanced' ? (
        <MessagesEditor
          projectId={projectId}
          messages={state.messages}
          onChange={(messages) => onChange({ messages })}
          error={errors.messages ? formatParamError(errors.messages, t) : null}
          disabled={disabled}
        />
      ) : (
        <>
          <FormField id={`${id}-system`} label={t('System prompt')} optional>
            <Textarea
              id={`${id}-system`}
              value={state.system}
              disabled={disabled}
              onChange={(event) => onChange({ system: event.target.value })}
              placeholder={t('How the model should behave')}
              className="min-h-[60px] resize-y text-[13px]"
              rows={2}
            />
          </FormField>

          <FormField id={`${id}-message`} label={t('Message')}>
            <Textarea
              id={`${id}-message`}
              value={state.message}
              disabled={disabled}
              onChange={(event) => onChange({ message: event.target.value })}
              placeholder={t('What to ask the model')}
              className="min-h-[100px] resize-y text-[13px]"
              rows={4}
            />
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-8 text-[13px]"
                disabled={disabled}
                onClick={() => setExplorerOpen(true)}
              >
                <Paperclip className="me-1.5 h-3.5 w-3.5" />
                {t('Attach image')}
              </Button>
              {state.image ? (
                <Badge
                  variant="secondary"
                  className="h-6 max-w-full gap-1 px-2 py-0 text-[12px] font-normal"
                  title={state.image.name}
                >
                  <Image className="shrink-0" />
                  <span className="min-w-0 truncate">{state.image.name}</span>
                  <button
                    type="button"
                    onClick={() => onChange({ image: null })}
                    disabled={disabled}
                    className="shrink-0 rounded-full text-muted-foreground hover:bg-muted-foreground/20 hover:text-foreground disabled:pointer-events-none"
                    aria-label={t('Remove image')}
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              ) : null}
            </div>
          </FormField>
        </>
      )}

      <div className="border-t border-border pt-4">
        <SwitchRow
          id={`${id}-stream`}
          label={t('Stream the answer')}
          description={t('Show the answer as the model writes it.')}
          checked={state.stream && !streamBlocker}
          onCheckedChange={(stream) => onChange({ stream })}
          disabled={disabled || !!streamBlocker}
          disabledTooltip={streamBlockedTooltip}
        />
      </div>

      <div className="border-t border-border pt-4">
        <SwitchRow
          id={`${id}-async`}
          label={t('Run in the background')}
          description={t(
            'The request returns right away and the generation finishes in the background. Only then is the answer kept with the generation.',
          )}
          checked={state.async}
          onCheckedChange={(checked) => onChange({ async: checked })}
          disabled={disabled}
        />
      </div>

      <StorageFileExplorerDialog
        open={explorerOpen}
        onOpenChange={setExplorerOpen}
        projectId={projectId}
        title={t('Attach image')}
        description={t(
          'Choose a bucket, then pick a PNG, JPEG, WebP or GIF image of up to 5 MB.',
        )}
        confirmLabel={t('Attach')}
        accept={MESSAGE_IMAGE_ACCEPT}
        acceptMismatchTooltip={t('Choose a PNG, JPEG, WebP or GIF image.')}
        initialBucketId={state.image?.bucketId}
        // Above the drawer the dialog opens from.
        aboveWizard
        onConfirm={(selection) => void attachImage(selection)}
      />
    </>
  )
}

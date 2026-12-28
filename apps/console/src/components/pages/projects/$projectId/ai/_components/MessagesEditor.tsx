import { useId, useRef, useState } from 'react'
import { Database, Image, Link, Plus, Trash2, Upload, X } from 'lucide-react'
import { toast } from 'sonner'
import {
  StorageFileExplorerDialog,
  type StorageFileSelection,
} from '@/components/global/shared/StorageFileExplorerDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import {
  AI_MESSAGE_PART_TYPES,
  AI_MESSAGE_ROLES,
  createMessageDraft,
  createPartDraft,
  createToolCallDraft,
  nextRole,
  toolCallIdsBefore,
  type AIMessagePartType,
  type MessageDraft,
  type MessagePartDraft,
  type ToolCallDraft,
} from '@/lib/ai/message-drafts'
import {
  MESSAGE_IMAGE_ACCEPT,
  MESSAGE_IMAGE_MAX_BYTES,
  readBlobAsDataUrl,
} from '@/lib/ai/message-image'
import { fetchFile } from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { EnumSelect, FormField } from './GenerationFormFields'

/** What each role's content is for. English source copy. */
const CONTENT_PLACEHOLDERS: Record<MessageDraft['role'], string> = {
  system: 'How the model should behave',
  user: 'What to ask the model',
  assistant: 'What the model answered',
  tool: 'What the tool returned',
}

/** The kind of part a file from the device is sent as. */
function getPartType(mimeType: string): AIMessagePartType {
  if (mimeType.startsWith('image/')) return 'image'
  if (mimeType.startsWith('audio/')) return 'audio'
  if (mimeType.startsWith('video/')) return 'video'
  return 'file'
}

/**
 * Every message the API takes, one by one: a role and its content, the
 * images, files, audio and videos of a user message, the tool calls of an
 * assistant message, and the tool call a tool message answers.
 */
export function MessagesEditor({
  projectId,
  messages,
  onChange,
  error,
  disabled,
}: {
  projectId: string
  messages: MessageDraft[]
  onChange: (messages: MessageDraft[]) => void
  error?: string | null
  disabled: boolean
}) {
  const t = useT()
  const idPrefix = useId()
  const uploadInput = useRef<HTMLInputElement>(null)
  // The message a file from Storage or the device goes to.
  const [target, setTarget] = useState<string | null>(null)
  const [explorerOpen, setExplorerOpen] = useState(false)

  const update = (key: string, patch: Partial<MessageDraft>) =>
    onChange(
      messages.map((message) =>
        message.key === key ? { ...message, ...patch } : message,
      ),
    )

  const updatePart = (
    message: MessageDraft,
    key: string,
    patch: Partial<MessagePartDraft>,
  ) =>
    update(message.key, {
      parts: message.parts.map((part) =>
        part.key === key ? { ...part, ...patch } : part,
      ),
    })

  const updateToolCall = (
    message: MessageDraft,
    key: string,
    patch: Partial<ToolCallDraft>,
  ) =>
    update(message.key, {
      toolCalls: message.toolCalls.map((call) =>
        call.key === key ? { ...call, ...patch } : call,
      ),
    })

  const addPart = (messageKey: string, part: MessagePartDraft) =>
    onChange(
      messages.map((message) =>
        message.key === messageKey
          ? { ...message, parts: [...message.parts, part] }
          : message,
      ),
    )

  const attachFromStorage = async (selection: StorageFileSelection) => {
    if (!target) return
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
      addPart(target, {
        ...createPartDraft('image'),
        storage: {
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

  const attachFromDevice = async (file: File | undefined) => {
    if (!file || !target) return
    if (file.size > MESSAGE_IMAGE_MAX_BYTES) {
      toast.error(t('The file is larger than 5 MB.'))
      return
    }
    try {
      const url = await readBlobAsDataUrl(file)
      const type = getPartType(file.type)
      addPart(target, {
        ...createPartDraft(type),
        url,
        // Shown for any part, sent with a file only.
        name: file.name,
      })
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  return (
    <FormField
      id={`${idPrefix}-messages`}
      label={t('Messages')}
      hint={t(
        'The conversation so far, oldest first. The model answers the last message.',
      )}
      error={error}
    >
      {messages.map((message, index) => {
        const id = `${idPrefix}-${message.key}`
        const callIds = toolCallIdsBefore(messages, index)
        return (
          <div
            key={message.key}
            className="space-y-3 rounded-md border border-border p-3"
          >
            <div className="flex items-center gap-2">
              <div className="w-36">
                <EnumSelect
                  id={`${id}-role`}
                  value={message.role}
                  onChange={(role) =>
                    update(message.key, {
                      role: role as MessageDraft['role'],
                    })
                  }
                  options={AI_MESSAGE_ROLES}
                  disabled={disabled}
                />
              </div>
              <p className="min-w-0 flex-1 text-[12px] text-muted-foreground">
                {t('Message {index}').replace('{index}', String(index + 1))}
              </p>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-7 w-7 text-muted-foreground"
                disabled={disabled || messages.length === 1}
                onClick={() =>
                  onChange(messages.filter((item) => item.key !== message.key))
                }
                aria-label={t('Remove message')}
              >
                <Trash2 className="h-3.5 w-3.5" />
              </Button>
            </div>

            {message.role === 'tool' ? (
              <FormField id={`${id}-call`} label={t('Tool call ID')}>
                <Input
                  id={`${id}-call`}
                  value={message.toolCallId}
                  disabled={disabled}
                  onChange={(event) =>
                    update(message.key, { toolCallId: event.target.value })
                  }
                  list={`${id}-calls`}
                  placeholder="call_1"
                  autoComplete="off"
                  spellCheck={false}
                  dir="ltr"
                  className="h-9 font-mono text-[13px]"
                />
                <datalist id={`${id}-calls`}>
                  {callIds.map((callId) => (
                    <option key={callId} value={callId} />
                  ))}
                </datalist>
              </FormField>
            ) : null}

            <Textarea
              id={`${id}-content`}
              aria-label={t('Content')}
              value={message.content}
              disabled={disabled}
              onChange={(event) =>
                update(message.key, { content: event.target.value })
              }
              placeholder={t(CONTENT_PLACEHOLDERS[message.role])}
              className="max-h-60 min-h-[60px] resize-y text-[13px]"
              rows={2}
            />

            {message.role === 'user' ? (
              <div className="space-y-2">
                {message.parts.map((part) => (
                  <div key={part.key} className="flex items-start gap-2">
                    <div className="w-28 shrink-0">
                      <EnumSelect
                        value={part.type}
                        onChange={(type) =>
                          updatePart(message, part.key, {
                            type: type as AIMessagePartType,
                          })
                        }
                        options={
                          part.storage ? ['image'] : AI_MESSAGE_PART_TYPES
                        }
                        disabled={disabled || !!part.storage}
                      />
                    </div>
                    {part.storage || part.url.startsWith('data:') ? (
                      <Badge
                        variant="secondary"
                        className="h-9 min-w-0 flex-1 justify-start gap-1.5 px-3 text-[13px] font-normal"
                        title={part.storage?.name ?? part.name}
                      >
                        {part.storage ? (
                          <Image className="shrink-0" />
                        ) : (
                          <Upload className="shrink-0" />
                        )}
                        <span className="min-w-0 truncate">
                          {part.storage?.name ||
                            part.name ||
                            t('File from your device')}
                        </span>
                      </Badge>
                    ) : (
                      <div className="flex min-w-0 flex-1 flex-col gap-2 sm:flex-row">
                        <Input
                          aria-label={t('URL')}
                          value={part.url}
                          disabled={disabled}
                          onChange={(event) =>
                            updatePart(message, part.key, {
                              url: event.target.value,
                            })
                          }
                          placeholder="https://"
                          autoComplete="off"
                          spellCheck={false}
                          dir="ltr"
                          className="h-9 min-w-0 flex-1 font-mono text-[13px]"
                        />
                        {part.type === 'file' ? (
                          <Input
                            aria-label={t('File name')}
                            value={part.name}
                            disabled={disabled}
                            onChange={(event) =>
                              updatePart(message, part.key, {
                                name: event.target.value,
                              })
                            }
                            placeholder={t('File name')}
                            autoComplete="off"
                            className="h-9 text-[13px] sm:w-36"
                          />
                        ) : null}
                      </div>
                    )}
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      className="h-9 w-9 shrink-0 text-muted-foreground"
                      disabled={disabled}
                      onClick={() =>
                        update(message.key, {
                          parts: message.parts.filter(
                            (item) => item.key !== part.key,
                          ),
                        })
                      }
                      aria-label={t('Remove attachment')}
                    >
                      <X className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                ))}
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    disabled={disabled}
                    onClick={() =>
                      addPart(message.key, createPartDraft('image'))
                    }
                  >
                    <Link className="me-1.5 h-3.5 w-3.5" />
                    {t('Add URL')}
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    disabled={disabled}
                    onClick={() => {
                      setTarget(message.key)
                      uploadInput.current?.click()
                    }}
                  >
                    <Upload className="me-1.5 h-3.5 w-3.5" />
                    {t('Upload file')}
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    disabled={disabled}
                    onClick={() => {
                      setTarget(message.key)
                      setExplorerOpen(true)
                    }}
                  >
                    <Database className="me-1.5 h-3.5 w-3.5" />
                    {t('Image from Storage')}
                  </Button>
                </div>
              </div>
            ) : null}

            {message.role === 'assistant' ? (
              <div className="space-y-2">
                {message.toolCalls.map((call) => (
                  <div
                    key={call.key}
                    className="space-y-2 rounded-md bg-muted/40 p-2.5"
                  >
                    <div className="flex items-center gap-2">
                      <Input
                        aria-label={t('Tool call ID')}
                        value={call.id}
                        disabled={disabled}
                        onChange={(event) =>
                          updateToolCall(message, call.key, {
                            id: event.target.value,
                          })
                        }
                        placeholder="call_1"
                        autoComplete="off"
                        spellCheck={false}
                        dir="ltr"
                        className="h-9 min-w-0 flex-1 font-mono text-[13px]"
                      />
                      <Input
                        aria-label={t('Tool name')}
                        value={call.name}
                        disabled={disabled}
                        onChange={(event) =>
                          updateToolCall(message, call.key, {
                            name: event.target.value,
                          })
                        }
                        placeholder="getWeather"
                        autoComplete="off"
                        spellCheck={false}
                        dir="ltr"
                        className="h-9 min-w-0 flex-1 font-mono text-[13px]"
                      />
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="h-9 w-9 shrink-0 text-muted-foreground"
                        disabled={disabled}
                        onClick={() =>
                          update(message.key, {
                            toolCalls: message.toolCalls.filter(
                              (item) => item.key !== call.key,
                            ),
                          })
                        }
                        aria-label={t('Remove tool call')}
                      >
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                    <Textarea
                      aria-label={t('Arguments')}
                      value={call.arguments}
                      disabled={disabled}
                      onChange={(event) =>
                        updateToolCall(message, call.key, {
                          arguments: event.target.value,
                        })
                      }
                      placeholder='{"city":"Prague"}'
                      spellCheck={false}
                      dir="ltr"
                      className="max-h-40 min-h-[40px] resize-y font-mono text-[13px]"
                      rows={1}
                    />
                  </div>
                ))}
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-8 text-[13px]"
                  disabled={disabled}
                  onClick={() =>
                    update(message.key, {
                      toolCalls: [...message.toolCalls, createToolCallDraft()],
                    })
                  }
                >
                  <Plus className="me-1.5 h-3.5 w-3.5" />
                  {t('Add tool call')}
                </Button>
              </div>
            ) : null}
          </div>
        )
      })}

      <div>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 text-[13px]"
          disabled={disabled}
          onClick={() =>
            onChange([
              ...messages,
              createMessageDraft(nextRole(messages[messages.length - 1])),
            ])
          }
        >
          <Plus className="me-1.5 h-3.5 w-3.5" />
          {t('Add message')}
        </Button>
      </div>

      <input
        ref={uploadInput}
        type="file"
        className="hidden"
        onChange={(event) => {
          void attachFromDevice(event.target.files?.[0])
          event.target.value = ''
        }}
      />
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
        // Above the drawer the dialog opens from.
        aboveWizard
        onConfirm={(selection) => void attachFromStorage(selection)}
      />
    </FormField>
  )
}

import { useState, type ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { Bell, Info, Mail, Phone } from 'lucide-react'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { EmailPreview } from '@/components/global/shared/EmailPreview'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useT } from '@/lib/i18n/translate'
import { getMessageProviders } from '@/lib/messaging/message-preview'
import { cn } from '@/lib/utils'
import { EmailAttachmentRow } from './EmailAttachmentRow'
import { MessageProviders } from './MessageProviders'

type EmailBodyView = 'preview' | 'source'

/** Fields of a message's `data`, read defensively: older messages differ. */
function readString(data: Record<string, unknown>, key: string): string {
  const value = data[key]
  return typeof value === 'string' ? value : ''
}

function readIds(value: unknown): string[] {
  if (!Array.isArray(value)) return []
  return value.filter(
    (item): item is string => typeof item === 'string' && item.trim() !== '',
  )
}

/** Storage files as `bucketId:fileId`, from strings or `{ bucketId, fileId }`. */
function readFileRefs(value: unknown): string[] {
  const items = Array.isArray(value) ? value : value ? [value] : []
  const refs: string[] = []
  for (const item of items) {
    if (typeof item === 'string' && item.includes(':')) {
      refs.push(item)
    } else if (item && typeof item === 'object') {
      const { bucketId, fileId } = item as Record<string, unknown>
      if (typeof bucketId === 'string' && typeof fileId === 'string') {
        refs.push(`${bucketId}:${fileId}`)
      }
    }
  }
  return refs
}

/**
 * What a sent or scheduled message says, as its recipients see it: the email
 * rendered with its source a click away, the SMS text, or the notification.
 */
export function MessageContentCard({
  projectId,
  message,
  targetsById,
  buckets,
}: {
  projectId: string
  message: Models.Message
  targetsById: Record<string, Models.Target | undefined>
  buckets: readonly { $id: string; name: string }[]
}) {
  const t = useT()
  const data = (message.data ?? {}) as Record<string, unknown>
  const Icon =
    message.providerType === 'sms'
      ? Phone
      : message.providerType === 'push'
        ? Bell
        : Mail
  const channelLabel =
    message.providerType === 'sms'
      ? t('SMS')
      : message.providerType === 'push'
        ? t('Push notification')
        : t('Email')

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center justify-between gap-3 px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {t('Content')}
          </h3>
          <p className="flex items-center gap-1.5 text-[12px] leading-4 text-muted-foreground">
            <Icon className="h-3.5 w-3.5" aria-hidden />
            {channelLabel}
            {getMessageProviders(message).length > 0 && (
              <>
                <span aria-hidden>·</span>
                <MessageProviders message={message} named />
              </>
            )}
          </p>
        </div>
      </div>
      <div className="border-t border-border" />
      {message.providerType === 'email' ? (
        <EmailContent
          projectId={projectId}
          data={data}
          targetsById={targetsById}
          buckets={buckets}
        />
      ) : message.providerType === 'sms' ? (
        <SmsContent content={readString(data, 'content')} />
      ) : (
        <PushContent projectId={projectId} data={data} buckets={buckets} />
      )}
    </div>
  )
}

function EmailContent({
  projectId,
  data,
  targetsById,
  buckets,
}: {
  projectId: string
  data: Record<string, unknown>
  targetsById: Record<string, Models.Target | undefined>
  buckets: readonly { $id: string; name: string }[]
}) {
  const t = useT()
  const [view, setView] = useState<EmailBodyView>('preview')
  const subject = readString(data, 'subject')
  const content = readString(data, 'content')
  const html = data.html === true
  const cc = readIds(data.cc)
  const bcc = readIds(data.bcc)
  const attachments = readFileRefs(data.attachments)
  const identifiers = (ids: string[]) =>
    ids.map((id) => targetsById[id]?.identifier || id).join(', ')

  return (
    <div>
      <dl className="divide-y divide-border">
        <Field label={t('Subject')}>
          <span className="font-medium text-foreground">
            {subject || t('No subject')}
          </span>
        </Field>
        {cc.length > 0 && <Field label={t('CC')}>{identifiers(cc)}</Field>}
        {bcc.length > 0 && <Field label={t('BCC')}>{identifiers(bcc)}</Field>}
        <Field label={t('Format')}>{html ? t('HTML') : t('Plain text')}</Field>
      </dl>
      <div className="border-t border-border px-6 py-4">
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-[13px] font-medium text-foreground">{t('Body')}</p>
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            value={view}
            onValueChange={(value) => {
              if (value === 'preview' || value === 'source') setView(value)
            }}
          >
            <ToggleGroupItem value="preview" className="h-8 px-3 text-[12px]">
              {t('Preview')}
            </ToggleGroupItem>
            <ToggleGroupItem value="source" className="h-8 px-3 text-[12px]">
              {t('Source')}
            </ToggleGroupItem>
          </ToggleGroup>
        </div>
        {view === 'preview' ? (
          <EmailPreview content={content} html={html} className="h-[28rem]" />
        ) : (
          <div role="group" aria-label={t('Body')}>
            <CodeBlock
              code={content}
              language="markup"
              fixedHeight="28rem"
              wrapLines
              copyInside
            />
          </div>
        )}
      </div>
      {attachments.length > 0 && (
        <div className="border-t border-border px-6 py-4">
          <p className="mb-3 text-[13px] font-medium text-foreground">
            {t('Attachments')}
          </p>
          <ul className="grid gap-2 md:grid-cols-2">
            {attachments.map((ref) => (
              <EmailAttachmentRow
                key={ref}
                projectId={projectId}
                compoundId={ref}
                buckets={buckets}
                isDraft={false}
                onRemove={() => undefined}
              />
            ))}
          </ul>
        </div>
      )}
    </div>
  )
}

function SmsContent({ content }: { content: string }) {
  const t = useT()
  return (
    <div className="px-6 py-6">
      <div className="mx-auto flex max-w-md flex-col items-end gap-2">
        <p className="w-fit max-w-full whitespace-pre-wrap break-words rounded-2xl rounded-ee-md bg-muted px-4 py-2.5 text-[14px] leading-5 text-foreground">
          {content.trim() || t('No content')}
        </p>
        <p className="text-[11px] tabular-nums text-muted-foreground">
          {[...content].length === 1
            ? t('1 character')
            : t('{count} characters').replace(
                '{count}',
                [...content].length.toLocaleString(),
              )}
        </p>
      </div>
    </div>
  )
}

function PushContent({
  projectId,
  data,
  buckets,
}: {
  projectId: string
  data: Record<string, unknown>
  buckets: readonly { $id: string; name: string }[]
}) {
  const t = useT()
  const title = readString(data, 'title')
  const body = readString(data, 'body')
  const image = readFileRefs(data.image)[0]
  const custom =
    data.data && typeof data.data === 'object'
      ? Object.entries(data.data as Record<string, unknown>)
      : []
  const dataOnly = !title && !body && custom.length > 0
  const badge =
    typeof data.badge === 'number' || typeof data.badge === 'string'
      ? String(data.badge)
      : ''
  const options: { label: string; value: string }[] = [
    {
      label: t('Priority'),
      value: data.priority === 'high' ? t('High') : t('Normal'),
    },
    { label: t('Action'), value: readString(data, 'action') },
    { label: t('Sound'), value: readString(data, 'sound') },
    { label: t('Badge'), value: badge },
    { label: t('Icon'), value: readString(data, 'icon') },
    { label: t('Color'), value: readString(data, 'color') },
    { label: t('Tag'), value: readString(data, 'tag') },
    {
      label: t('Content available'),
      value: data.contentAvailable === true ? t('Yes') : '',
    },
    { label: t('Critical'), value: data.critical === true ? t('Yes') : '' },
  ].filter((option) => option.value !== '')

  return (
    <div>
      <div className="px-6 py-6">
        {dataOnly ? (
          <div className="mx-auto flex max-w-md items-start gap-3 rounded-lg bg-muted/60 px-4 py-3">
            <Info
              className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground"
              aria-hidden
            />
            <div className="min-w-0 text-[13px] leading-5">
              <p className="font-medium text-foreground">
                {t('Data-only push')}
              </p>
              <p className="mt-0.5 text-muted-foreground">
                {t(
                  "Devices don't show a notification for this push. Your app receives the custom data below and handles it.",
                )}
              </p>
            </div>
          </div>
        ) : (
          <div className="mx-auto flex max-w-md items-start gap-3 rounded-2xl border border-border bg-background px-4 py-3.5 shadow-sm">
            <span
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground"
              aria-hidden
            >
              <Bell className="h-4 w-4" />
            </span>
            <div className="min-w-0 flex-1">
              <p className="truncate text-[13px] font-semibold text-foreground">
                {title || t('No title')}
              </p>
              <p className="mt-0.5 whitespace-pre-wrap break-words text-[13px] leading-5 text-muted-foreground">
                {body || t('No content')}
              </p>
            </div>
          </div>
        )}
      </div>
      {image && (
        <div className="border-t border-border px-6 py-4">
          <p className="mb-3 text-[13px] font-medium text-foreground">
            {t('Image')}
          </p>
          <ul className="grid gap-2 md:grid-cols-2">
            <EmailAttachmentRow
              projectId={projectId}
              compoundId={image}
              buckets={buckets}
              isDraft={false}
              onRemove={() => undefined}
            />
          </ul>
        </div>
      )}
      <dl className="divide-y divide-border border-t border-border">
        {options.map((option) => (
          <Field key={option.label} label={option.label}>
            {option.value}
          </Field>
        ))}
      </dl>
      {custom.length > 0 && (
        <div className="border-t border-border px-6 py-4">
          <p className="mb-3 text-[13px] font-medium text-foreground">
            {t('Custom data')}
          </p>
          <dl className="overflow-hidden rounded-lg border border-border">
            {custom.map(([key, value], index) => (
              <div
                key={key}
                className={cn(
                  'grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)] gap-4 px-4 py-2.5 font-mono text-[12px]',
                  index > 0 && 'border-t border-border',
                )}
              >
                <dt className="truncate text-muted-foreground" title={key}>
                  {key}
                </dt>
                <dd className="break-all text-foreground">{String(value)}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
    </div>
  )
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid gap-1 px-6 py-3 text-[13px] sm:grid-cols-[160px_minmax(0,1fr)] sm:gap-4">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words text-foreground">{children}</dd>
    </div>
  )
}

import { useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import {
  adminPreview,
  type NotificationType,
} from '@/lib/appwrite/admin-preview'
import { isOneOf, NOTIFICATION_TYPES } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import { adminUserQueryOptions } from '@/lib/react-query/hooks/admin'
import {
  ActionDialog,
  Field,
  OptionSelect,
  ReasonField,
  Subject,
  toastActionError,
} from './ActionDialog'
import type { ActionTarget } from './BlockActions'

/** Cloud's limits on a notification's text. */
const TITLE_MAX_LENGTH = 128
const BODY_MAX_LENGTH = 1024

/**
 * Send a notification to one console user: `POST /v1/admin/notifications`.
 * A link fills it in with `?title=`, `?body=` and the type as `?value=`.
 */
export function NotificationAction({
  search,
  target,
  onClose,
}: {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}) {
  const userId = target.userId ?? ''
  const user = useQuery(adminUserQueryOptions(userId))
  const [type, setType] = useState<NotificationType>(
    isOneOf(search.value, NOTIFICATION_TYPES) ? search.value : 'info',
  )
  const [title, setTitle] = useState(search.title ?? '')
  const [body, setBody] = useState(search.body ?? '')
  const [reason, setReason] = useState(search.reason ?? '')

  const mutation = useMutation({
    mutationFn: () =>
      adminPreview.createNotification({
        userId,
        title: title.trim(),
        body: body.trim(),
        type,
        reason: reason.trim(),
      }),
    onSuccess: () => {
      toast.success('Notification sent')
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Send notification"
      description="Shows in the user's notification center and as a push on every phone they use the mobile app on. It cannot be taken back, and sending it again delivers it again."
      confirmLabel="Send"
      pending={mutation.isPending}
      disabled={!userId || !title.trim() || !body.trim() || !reason.trim()}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'notification',
        value: type,
        title,
        body,
        reason,
      }}
    >
      <Subject label="User">
        {user.data?.name || user.data?.email || userId || '-'}
      </Subject>
      <Field label="Type" htmlFor="notification-type">
        <OptionSelect
          id="notification-type"
          value={type}
          onChange={setType}
          options={NOTIFICATION_TYPES}
        />
      </Field>
      <Field label="Title" htmlFor="notification-title">
        <Input
          id="notification-title"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          maxLength={TITLE_MAX_LENGTH}
          className="h-9 text-[13px]"
          autoComplete="off"
          autoFocus
        />
      </Field>
      <Field
        label="Message"
        htmlFor="notification-body"
        hint="Plain text. Cloud refuses anything that reads as an HTML tag."
      >
        <Textarea
          id="notification-body"
          value={body}
          onChange={(e) => setBody(e.target.value)}
          maxLength={BODY_MAX_LENGTH}
          rows={4}
          className="text-[13px]"
        />
      </Field>
      <ReasonField
        id="notification-reason"
        value={reason}
        onChange={setReason}
      />
    </ActionDialog>
  )
}

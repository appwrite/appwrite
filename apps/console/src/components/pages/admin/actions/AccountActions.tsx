import { useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import type { AdminSearch } from '@/lib/admin/search'
import {
  adminUserQueryOptions,
  useAdminRefresh,
} from '@/lib/react-query/hooks/admin'
import {
  ActionDialog,
  ReasonField,
  Subject,
  toastActionError,
} from './ActionDialog'
import type { ActionTarget } from './BlockActions'

type ActionProps = {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}

type AccountAction = 'password' | 'sessions' | 'mfa'

const ACCOUNT_COPY: Record<
  AccountAction,
  {
    title: string
    description: string
    confirm: string
    done: string
    reason?: string
  }
> = {
  password: {
    title: 'Delete password',
    description:
      'For a password that leaked. It stops working, pending password resets are cancelled and the user is signed out of every session. They set a new password with Forgot password. No email is sent.',
    confirm: 'Delete password',
    done: 'Password deleted',
  },
  sessions: {
    title: 'Sign out everywhere',
    description:
      'For a session that was stolen. Every Console session ends. Their password, MFA and API keys stay, so they can sign in again right away. No email is sent.',
    confirm: 'Sign out',
    done: 'Signed out everywhere',
  },
  mfa: {
    title: 'Turn off MFA',
    description:
      'For a user who lost their authenticator and recovery codes. Both are deleted, MFA is turned off and the user is signed out of every session; they sign in with their password alone. No email is sent.',
    confirm: 'Turn off MFA',
    done: 'MFA turned off',
    reason: 'Also note how the user proved who they are.',
  },
}

/**
 * Delete a console user's password, sessions or MFA:
 * `DELETE /v1/admin/users/:id/{password,sessions,mfa}`.
 */
export function AccountAction({
  search,
  target,
  onClose,
  action,
}: ActionProps & { action: AccountAction }) {
  const refresh = useAdminRefresh()
  const queryClient = useQueryClient()
  const userId = target.userId ?? ''
  const user = useQuery(adminUserQueryOptions(userId))
  const [reason, setReason] = useState(search.reason ?? '')
  const copy = ACCOUNT_COPY[action]

  const mutation = useMutation({
    mutationFn: async () => {
      const params = { userId, reason: reason.trim() }
      if (action === 'password') await adminPreview.deleteUserPassword(params)
      else if (action === 'sessions')
        await adminPreview.deleteUserSessions(params)
      else await adminPreview.deleteUserMFA(params)
    },
    onSuccess: async () => {
      toast.success(copy.done)
      // Every action here ends the user's sessions. Their Sessions list may
      // be cached off screen, which `refresh` skips, and Admin doesn't
      // refetch on mount: reload all of this user's cached data now.
      await Promise.all([
        refresh(),
        queryClient.refetchQueries({ queryKey: ['admin', 'user', userId] }),
      ])
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={copy.title}
      description={copy.description}
      confirmLabel={copy.confirm}
      destructive
      pending={mutation.isPending}
      disabled={!userId || !reason.trim()}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action, reason }}
    >
      <Subject label="User">
        {user.data?.name || user.data?.email || userId || '-'}
      </Subject>
      {copy.reason ? (
        <p className="text-[12px] text-muted-foreground">{copy.reason}</p>
      ) : null}
      <ReasonField
        id={`${action}-reason`}
        value={reason}
        onChange={setReason}
      />
    </ActionDialog>
  )
}

/**
 * Mark a console user's email verified or not:
 * `PATCH /v1/admin/users/:id/email-verification`. `?value=false` unverifies.
 */
export function VerificationAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const userId = target.userId ?? ''
  const user = useQuery(adminUserQueryOptions(userId))
  const verify = search.value !== 'false'
  const [reason, setReason] = useState(search.reason ?? '')

  const mutation = useMutation({
    mutationFn: () =>
      adminPreview.updateUserEmailVerification({
        userId,
        emailVerification: verify,
        reason: reason.trim(),
      }),
    onSuccess: async () => {
      toast.success(
        verify ? 'Email marked verified' : 'Email marked not verified',
      )
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={verify ? 'Mark email verified' : 'Mark email not verified'}
      description={
        verify
          ? 'For a user whose verification emails never arrive. No email is sent.'
          : 'The email counts as not verified until the user verifies it again. No email is sent.'
      }
      confirmLabel={verify ? 'Mark verified' : 'Mark not verified'}
      destructive={!verify}
      pending={mutation.isPending}
      disabled={!userId || !reason.trim()}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'verification',
        value: String(verify),
        reason,
      }}
    >
      <Subject label="User">
        {user.data?.name || user.data?.email || userId || '-'}
      </Subject>
      <Subject label="Email">{user.data?.email || '-'}</Subject>
      <ReasonField
        id="verification-reason"
        value={reason}
        onChange={setReason}
      />
    </ActionDialog>
  )
}

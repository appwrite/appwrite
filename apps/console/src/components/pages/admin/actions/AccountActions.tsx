import { useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Check } from 'lucide-react'
import { toast } from 'sonner'
import { Checkbox } from '@/components/ui/checkbox'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import type { AdminSearch } from '@/lib/admin/search'
import {
  adminUserNamesQueryOptions,
  adminUserQueryOptions,
  useAdminRefresh,
} from '@/lib/react-query/hooks/admin'
import { adminErrorMessage } from '../_components/AdminTable'
import { When } from '../_components/Cells'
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

const ACCOUNTS_COPY = {
  password: {
    title: 'Delete passwords',
    description:
      'For accounts someone else signed in to. Each password stops working, pending password resets are cancelled and every session ends. The owners set a new password with Forgot password. No email is sent.',
    confirm: 'Delete',
    noun: 'password',
    row: 'Password deleted',
    done: 'Deleted',
  },
  sessions: {
    title: 'Sign out accounts',
    description:
      'Every Console session of these accounts ends. Their passwords, MFA and API keys stay, so anyone who knows a password can sign in again right away. No email is sent.',
    confirm: 'Sign out',
    noun: 'account',
    row: 'Signed out',
    done: 'Signed out',
  },
} as const

/**
 * Delete the password or end the sessions of several console users on one
 * confirm, from a link such as `/admin/blocks?action=password&users=<id>,<id>`.
 * Each row names its account so a wrong ID stands out, and can be unticked. An
 * account that fails doesn't stop the others; confirming again retries only
 * the failed ones.
 */
export function AccountsAction({
  search,
  action,
  userIds,
  onClose,
}: {
  search: AdminSearch
  action: keyof typeof ACCOUNTS_COPY
  userIds: string[]
  onClose: () => void
}) {
  const refresh = useAdminRefresh()
  const people = useQuery(adminUserNamesQueryOptions(userIds))
  const [reason, setReason] = useState(search.reason ?? '')
  const [spared, setSpared] = useState<Set<string>>(new Set())
  const [done, setDone] = useState<Set<string>>(new Set())
  const [failed, setFailed] = useState<Map<string, string>>(new Map())
  const copy = ACCOUNTS_COPY[action]

  const missing = (id: string) => people.isSuccess && !people.data.has(id)
  const covered = userIds.filter((id) => !spared.has(id) && !missing(id))
  const picked = covered.filter((id) => !done.has(id))
  const count = (n: number) => `${n} ${copy.noun}${n === 1 ? '' : 's'}`

  const mutation = useMutation({
    mutationFn: async () => {
      const errors = new Map<string, string>()
      for (const userId of picked) {
        const params = { userId, reason: reason.trim() }
        try {
          if (action === 'password')
            await adminPreview.deleteUserPassword(params)
          else await adminPreview.deleteUserSessions(params)
          setDone((prev) => new Set(prev).add(userId))
        } catch (error) {
          errors.set(userId, adminErrorMessage(error))
        }
      }
      setFailed(errors)
      return { errors, attempted: picked.length }
    },
    onSuccess: ({ errors, attempted }) => {
      void refresh()
      if (errors.size === 0) {
        toast.success(`${copy.done} ${count(covered.length)}`)
        onClose()
        return
      }
      toast.error(
        `${errors.size} of ${attempted} failed. The rest are done; confirm again to retry.`,
      )
    },
    onError: toastActionError,
  })

  const spare = (id: string, keep: boolean) =>
    setSpared((prev) => {
      const next = new Set(prev)
      if (keep) next.delete(id)
      else next.add(id)
      return next
    })

  return (
    <ActionDialog
      title={copy.title}
      description={copy.description}
      confirmLabel={
        failed.size > 0
          ? 'Retry'
          : picked.length > 0
            ? `${copy.confirm} ${count(picked.length)}`
            : copy.confirm
      }
      destructive
      pending={mutation.isPending}
      disabled={picked.length === 0 || people.isLoading || !reason.trim()}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action,
        reason,
        users: userIds.filter((id) => !spared.has(id)).join(','),
      }}
    >
      <div className="divide-y divide-border overflow-hidden rounded-lg border border-border">
        {userIds.map((id) => {
          const user = people.data?.get(id)
          const error = failed.get(id)
          return (
            <label
              key={id}
              className="flex cursor-pointer items-start gap-3 px-3 py-2.5 hover:bg-accent/50"
            >
              <Checkbox
                aria-label={`Account ${id}`}
                checked={!spared.has(id) && !missing(id)}
                disabled={done.has(id) || missing(id) || mutation.isPending}
                onCheckedChange={(value) => spare(id, value === true)}
                className="mt-0.5"
              />
              <span className="min-w-0 flex-1 text-[13px]">
                <span className="flex items-center gap-1.5">
                  <span className="min-w-0 truncate font-medium text-foreground">
                    {user?.name || user?.email || id}
                  </span>
                  {done.has(id) ? (
                    <span className="ms-auto flex shrink-0 items-center gap-1 text-[12px] text-muted-foreground">
                      <Check className="h-3.5 w-3.5" />
                      {copy.row}
                    </span>
                  ) : null}
                </span>
                {user ? (
                  <span className="mt-0.5 block break-words text-[12px] text-muted-foreground">
                    <span className="font-mono">{id}</span>
                    {user.name && user.email ? ` · ${user.email}` : null}
                    {user.accessedAt ? (
                      <>
                        {' · last seen '}
                        <When date={user.accessedAt} />
                      </>
                    ) : null}
                  </span>
                ) : null}
                {missing(id) ? (
                  <span className="mt-0.5 block text-[12px] text-amber-700 dark:text-amber-400">
                    Not found: skipped.
                  </span>
                ) : null}
                {error ? (
                  <span className="mt-0.5 block text-[12px] text-destructive">
                    {error}
                  </span>
                ) : null}
              </span>
            </label>
          )
        })}
      </div>
      <ReasonField
        id={`${action}-accounts-reason`}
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

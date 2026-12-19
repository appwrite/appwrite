import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import { useEffect } from 'react'
import { Query, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { registerConsoleRealtimeListener } from '@/lib/realtime/console-hub'
import { ACCOUNT_CHANNELS, REALTIME_EVENTS } from '@/lib/realtime/constants'
import {
  mergeBeepPrefs,
  readBeepPrefs,
  type BeepPrefs,
} from '@/lib/notifications/beep-prefs'
import { DEFAULT_STALE_TIME, isClientQueryEnabled } from './constants'
import {
  changeAccountPrefs,
  syncConsoleAccountAfterMutation,
  type ConsoleAccountCache,
} from './auth'

export const CONSOLE_NOTIFICATIONS_LIMIT = 50

/** How often the inbox polls; realtime refreshes it sooner when available. */
const CONSOLE_NOTIFICATIONS_POLL_INTERVAL = 60_000

/** The most rows `notifications.updateMany` changes in one call. */
const NOTIFICATIONS_UPDATE_LIMIT = 100

/** Covers every console inbox query: the loaded rows and the unread count. */
const consoleInboxQueryKey = ['notifications', 'console'] as const

export const consoleNotificationsQueryKey = [
  ...consoleInboxQueryKey,
  CONSOLE_NOTIFICATIONS_LIMIT,
] as const

const consoleUnreadNotificationsQueryKey = [
  ...consoleInboxQueryKey,
  'unread',
] as const

export async function fetchConsoleNotifications(
  limit = CONSOLE_NOTIFICATIONS_LIMIT,
) {
  const response = await sdk.forConsole.notifications.list({
    queries: [Query.orderDesc('$updatedAt'), Query.limit(limit)],
  })

  return {
    notifications: response.notifications ?? [],
    total: response.total ?? 0,
  }
}

export function consoleNotificationsQueryOptions(
  enabled = isClientQueryEnabled,
) {
  return queryOptions({
    queryKey: consoleNotificationsQueryKey,
    queryFn: () => fetchConsoleNotifications(),
    enabled,
    staleTime: DEFAULT_STALE_TIME,
    refetchOnWindowFocus: true,
    refetchInterval: enabled ? CONSOLE_NOTIFICATIONS_POLL_INTERVAL : false,
  })
}

/**
 * Changes the read state of every notification of the signed-in user that
 * matches the queries, in pages of the server's limit. Returns how many changed.
 */
async function updateConsoleNotificationsRead(
  read: boolean,
  queries: string[],
): Promise<number> {
  let changed = 0
  let page = 0
  do {
    const response = await sdk.forConsole.notifications.updateMany({
      read,
      queries,
    })
    page = response.total
    changed += page
  } while (page >= NOTIFICATIONS_UPDATE_LIMIT)
  return changed
}

/** How many notifications of the signed-in user are unread, loaded or not. */
function consoleUnreadNotificationsQueryOptions(enabled: boolean) {
  return queryOptions({
    queryKey: consoleUnreadNotificationsQueryKey,
    queryFn: async () => {
      const response = await sdk.forConsole.notifications.list({
        queries: [Query.equal('read', [false]), Query.limit(1)],
      })
      return response.total
    },
    enabled,
    staleTime: DEFAULT_STALE_TIME,
    refetchOnWindowFocus: true,
    refetchInterval: enabled ? CONSOLE_NOTIFICATIONS_POLL_INTERVAL : false,
  })
}

export function useConsoleNotifications(enabled = true) {
  const queryClient = useQueryClient()
  const query = useQuery(consoleNotificationsQueryOptions(enabled))
  const unreadQuery = useQuery(
    consoleUnreadNotificationsQueryOptions(enabled && isClientQueryEnabled),
  )
  const listening = enabled && isClientQueryEnabled

  // Notifications created or read elsewhere (another tab, Beep) arrive over
  // realtime; the poll stays as the fallback.
  useEffect(() => {
    if (!listening) return
    let cancelled = false
    let unregister: (() => Promise<void>) | null = null
    void registerConsoleRealtimeListener([...ACCOUNT_CHANNELS], (response) => {
      if (
        cancelled ||
        !(response.events ?? []).some((event) =>
          event.includes(REALTIME_EVENTS.NOTIFICATIONS_ANY),
        )
      ) {
        return
      }
      void queryClient.invalidateQueries({ queryKey: consoleInboxQueryKey })
    }).then((dispose) => {
      if (cancelled) void dispose()
      else unregister = dispose
    })
    return () => {
      cancelled = true
      if (unregister) void unregister()
    }
  }, [listening, queryClient])

  const notifications = query.data?.notifications ?? []
  // The loaded rows stand in until the server's count arrives.
  const unreadCount = unreadQuery.isSuccess
    ? unreadQuery.data
    : notifications.filter((item) => !item.read).length

  return {
    notifications,
    total: query.data?.total ?? 0,
    unreadCount,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}

export function useUpdateConsoleNotificationRead() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      notificationId,
      read,
    }: {
      notificationId: string
      read: boolean
    }) => {
      return await sdk.forConsole.notifications.update({
        notificationId,
        read,
      })
    },
    onSuccess: (updated) => {
      const previous = queryClient
        .getQueryData<{
          notifications: Models.Notification[]
        }>(consoleNotificationsQueryKey)
        ?.notifications.find((item) => item.$id === updated.$id)
      if (previous && previous.read !== updated.read) {
        queryClient.setQueryData<number>(
          consoleUnreadNotificationsQueryKey,
          (count) =>
            count === undefined
              ? count
              : Math.max(0, count + (updated.read ? -1 : 1)),
        )
      }
      void queryClient.invalidateQueries({
        queryKey: consoleUnreadNotificationsQueryKey,
      })
      queryClient.setQueryData<{
        notifications: Models.Notification[]
        total: number
      }>(consoleNotificationsQueryKey, (current) => {
        if (!current) return current
        return {
          ...current,
          notifications: current.notifications.map((item) =>
            item.$id === updated.$id ? updated : item,
          ),
        }
      })
    },
  })
}

/** Marks every unread notification of the signed-in user read, loaded or not. */
export function useMarkAllConsoleNotificationsRead() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: () => updateConsoleNotificationsRead(true, []),
    onSuccess: () => {
      queryClient.setQueryData<{
        notifications: Models.Notification[]
        total: number
      }>(consoleNotificationsQueryKey, (current) => {
        if (!current) return current
        return {
          ...current,
          notifications: current.notifications.map((item) =>
            item.read ? item : { ...item, read: true },
          ),
        }
      })
      queryClient.setQueryData<number>(consoleUnreadNotificationsQueryKey, 0)
      void queryClient.invalidateQueries({ queryKey: consoleInboxQueryKey })
    },
  })
}

/**
 * Marks the notifications about an alert read once its detail is opened, as
 * Beep does. A failure only leaves them unread.
 */
export function useMarkAlertNotificationsRead(alertId: string | undefined) {
  const queryClient = useQueryClient()

  useEffect(() => {
    if (!alertId) return
    updateConsoleNotificationsRead(true, [
      Query.equal('subjectType', 'alerts'),
      Query.equal('subjectId', alertId),
    ])
      .then((changed) => {
        if (changed > 0) {
          void queryClient.invalidateQueries({
            queryKey: consoleInboxQueryKey,
          })
        }
      })
      .catch(() => {})
  }, [alertId, queryClient])
}

const BEEP_PREFS_MUTATION_KEY = ['account', 'prefs', 'beep'] as const

/**
 * Acknowledges the firing alert a notification is about, as Beep does from a
 * push. Alerts live in their project, so each call names it; that project's
 * alert feed refetches with the acknowledgement, and the inbox with the
 * notification's new status, which the server keeps for every member.
 */
export function useAcknowledgeAlert() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({
      projectId,
      alertId,
    }: {
      projectId: string
      alertId: string
    }) =>
      await sdk
        .forProject(projectId)
        .alerts.update({ alertId, acknowledged: true }),
    onSuccess: (_alert, { projectId }) =>
      queryClient.invalidateQueries({
        queryKey: ['alerts', 'project', projectId],
      }),
    onSettled: () =>
      queryClient.invalidateQueries({
        queryKey: consoleInboxQueryKey,
      }),
  })
}

/**
 * Push settings shared with Beep, read from the account and changed against
 * the server's latest prefs: Beep may have changed them on a phone, or
 * another tab may have changed other keys, since this tab loaded the account.
 * Changes run one at a time, so each one reads what the last one saved.
 */
export function useBeepPrefs(account: ConsoleAccountCache | undefined) {
  const queryClient = useQueryClient()
  const beep = readBeepPrefs(
    account?.prefs as Record<string, unknown> | undefined,
  )

  const mutation = useMutation({
    mutationKey: BEEP_PREFS_MUTATION_KEY,
    scope: { id: 'beep-prefs' },
    mutationFn: async (change: (current: BeepPrefs) => BeepPrefs) => {
      const updated = await changeAccountPrefs(
        (latest) => mergeBeepPrefs(latest, change(readBeepPrefs(latest))),
        'beep-push-settings',
        { force: true },
      )
      if (!updated) {
        // `changeAccountPrefs` skips writes while impersonating.
        throw new Error('Push settings were not saved.')
      }
      return updated
    },
    onMutate: (change) => {
      queryClient.setQueriesData<{ prefs?: Record<string, unknown> }>(
        { queryKey: ['account', 'console'] },
        (current) =>
          current
            ? {
                ...current,
                prefs: mergeBeepPrefs(
                  current.prefs,
                  change(readBeepPrefs(current.prefs)),
                ),
              }
            : current,
      )
    },
    onSuccess: (updatedAccount) => {
      // A queued change would be undone on screen until it saves, so the
      // last change in the queue syncs the account.
      if (
        queryClient.isMutating({ mutationKey: BEEP_PREFS_MUTATION_KEY }) > 1
      ) {
        return
      }
      syncConsoleAccountAfterMutation(queryClient, {
        apiResult: updatedAccount,
      })
    },
    onError: () => {
      // Drop the optimistic copy; the account reloads with what was saved.
      void queryClient.invalidateQueries({ queryKey: ['account', 'console'] })
    },
  })

  return {
    beep,
    error: mutation.error,
    change: mutation.mutate,
    isPending: mutation.isPending,
  }
}

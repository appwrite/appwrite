import { useCallback, useEffect, useMemo, useRef } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useConsoleImpersonationRevision } from '@/hooks/use-console-impersonation-revision'
import { randomUUID } from '@/lib/random-uuid'
import {
  buildMongoSavedScriptsPrefs,
  buildMongoShellHistoryPrefs,
  buildMongoShellStatePrefs,
  MAX_MONGO_SCRIPT_CHARS,
  MAX_SAVED_MONGO_SCRIPT_NAME_LENGTH,
  MAX_SAVED_MONGO_SCRIPTS,
  parseMongoSavedScripts,
  parseMongoShellHistory,
  parseMongoShellState,
  type MongoShellHistoryEntry,
  type PersistedMongoShellState,
  type SavedMongoScript,
  type UserPrefs,
} from '@/lib/user-prefs-keys'
import { changeAccountPrefs, syncConsoleAccountAfterMutation } from './auth'
import {
  consoleAccountQueryOptions,
  getConsoleAccountFromCache,
} from './console-account'
import { useConsoleTeam, useUpdateConsoleTeamPrefs } from './teams'

/** Typing in the shell saves its tabs after this pause, like the SQL editors. */
const MONGO_SHELL_PERSIST_DEBOUNCE_MS = 400

type AccountWithPrefs = { prefs?: Record<string, unknown> } | undefined

/** The signed-in account's prefs, with the newest cached copy on top. */
function useAccountPrefs(account: AccountWithPrefs): UserPrefs {
  const queryClient = useQueryClient()
  const revision = useConsoleImpersonationRevision()
  const { data: consoleAccount } = useQuery(
    consoleAccountQueryOptions({ revision }),
  )
  return useMemo(
    () => ({
      ...(account?.prefs ?? {}),
      ...(consoleAccount?.prefs ?? {}),
      ...(getConsoleAccountFromCache(queryClient)?.prefs ?? {}),
    }),
    [account?.prefs, consoleAccount?.prefs, queryClient],
  )
}

/**
 * Change account prefs in the cache at once and on the server after a pause.
 * Changes made during the pause go out together, and a pending change is sent
 * when the component unmounts instead of being dropped.
 */
function useDeferredAccountPrefs(reason: string): (patch: UserPrefs) => void {
  const queryClient = useQueryClient()
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const pendingRef = useRef<UserPrefs | null>(null)

  const flush = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current)
      timerRef.current = null
    }
    const patch = pendingRef.current
    pendingRef.current = null
    if (!patch) return
    void changeAccountPrefs((latest) => ({ ...latest, ...patch }), reason, {
      force: true,
    })
      .then((user) => {
        if (user)
          syncConsoleAccountAfterMutation(queryClient, { apiResult: user })
      })
      .catch(() => {
        // The cache keeps the change; the next write sends it again.
      })
  }, [queryClient, reason])

  useEffect(() => flush, [flush])

  return useCallback(
    (patch: UserPrefs) => {
      queryClient.setQueriesData<{ prefs?: Record<string, unknown> }>(
        { queryKey: ['account', 'console'] },
        (current) =>
          current
            ? { ...current, prefs: { ...current.prefs, ...patch } }
            : current,
      )
      pendingRef.current = { ...(pendingRef.current ?? {}), ...patch }
      if (timerRef.current !== null) clearTimeout(timerRef.current)
      timerRef.current = setTimeout(flush, MONGO_SHELL_PERSIST_DEBOUNCE_MS)
    },
    [flush, queryClient],
  )
}

/** The shell's open tabs for a database (`console.mongoShellState.<databaseId>`). */
export function useMongoShellState(
  databaseId: string,
  account: AccountWithPrefs,
) {
  const prefs = useAccountPrefs(account)
  const prefsRef = useRef(prefs)
  prefsRef.current = prefs
  const write = useDeferredAccountPrefs('mongo-shell-state')

  const readState = useCallback(
    (): PersistedMongoShellState | null =>
      parseMongoShellState(prefsRef.current, databaseId),
    [databaseId],
  )
  const saveState = useCallback(
    (state: PersistedMongoShellState) => {
      const next = buildMongoShellStatePrefs(databaseId, state)
      const key = Object.keys(next)[0]
      if (prefsRef.current[key] === next[key]) return
      write(next)
    },
    [databaseId, write],
  )
  return { readState, saveState }
}

/** Recent shell runs for a database (`console.mongoShellHistory.<databaseId>`). */
export function useMongoShellHistory(
  databaseId: string,
  account: AccountWithPrefs,
) {
  const queryClient = useQueryClient()
  const prefs = useAccountPrefs(account)
  const history = useMemo(
    () => parseMongoShellHistory(prefs, databaseId),
    [prefs, databaseId],
  )
  const write = useDeferredAccountPrefs('mongo-shell-history')

  const recordRun = useCallback(
    (script: string) => {
      const trimmed = script.trim()
      if (!trimmed || trimmed.length > MAX_MONGO_SCRIPT_CHARS) return
      const current = parseMongoShellHistory(
        getConsoleAccountFromCache(queryClient)?.prefs,
        databaseId,
      )
      const entry: MongoShellHistoryEntry = {
        id: randomUUID(),
        script: trimmed,
        ranAt: Date.now(),
      }
      write(
        buildMongoShellHistoryPrefs(databaseId, [
          entry,
          ...current.filter((item) => item.script !== trimmed),
        ]),
      )
    },
    [databaseId, queryClient, write],
  )

  const removeRun = useCallback(
    (id: string) => {
      const current = parseMongoShellHistory(
        getConsoleAccountFromCache(queryClient)?.prefs,
        databaseId,
      )
      write(
        buildMongoShellHistoryPrefs(
          databaseId,
          current.filter((item) => item.id !== id),
        ),
      )
    },
    [databaseId, queryClient, write],
  )

  const clearHistory = useCallback(() => {
    write(buildMongoShellHistoryPrefs(databaseId, []))
  }, [databaseId, write])

  return { history, recordRun, removeRun, clearHistory }
}

export type MongoSavedScriptLevel = 'user' | 'team'

/** The list with `entry` first, replacing the script with the same id. */
function withScript(
  list: SavedMongoScript[],
  entry: SavedMongoScript,
): SavedMongoScript[] {
  const rest = list.filter((item) => item.id !== entry.id)
  if (rest.length >= MAX_SAVED_MONGO_SCRIPTS) {
    throw new Error(`You can save up to ${MAX_SAVED_MONGO_SCRIPTS} scripts`)
  }
  return [entry, ...rest]
}

/** Saved shell scripts of the account and of the team, for a database. */
export function useMongoSavedScripts(
  databaseId: string,
  account: AccountWithPrefs,
  teamId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const prefs = useAccountPrefs(account)
  const { data: team } = useConsoleTeam(teamId)
  const updateTeamPrefs = useUpdateConsoleTeamPrefs(teamId)

  const userScripts = useMemo(
    () => parseMongoSavedScripts(prefs, databaseId),
    [prefs, databaseId],
  )
  const teamPrefs = team?.prefs as Record<string, unknown> | undefined
  const teamScripts = useMemo(
    () => (teamPrefs ? parseMongoSavedScripts(teamPrefs, databaseId) : []),
    [teamPrefs, databaseId],
  )

  const changeList = useCallback(
    async (
      level: MongoSavedScriptLevel,
      change: (list: SavedMongoScript[]) => SavedMongoScript[],
    ) => {
      if (level === 'team') {
        if (!teamId)
          throw new Error('This project has no team to share scripts with')
        await updateTeamPrefs.mutateAsync((fresh) =>
          buildMongoSavedScriptsPrefs(
            databaseId,
            change(parseMongoSavedScripts(fresh, databaseId)),
          ),
        )
        return
      }
      const user = await changeAccountPrefs(
        (latest) => ({
          ...latest,
          ...buildMongoSavedScriptsPrefs(
            databaseId,
            change(parseMongoSavedScripts(latest, databaseId)),
          ),
        }),
        'mongo-saved-scripts',
      )
      if (user)
        syncConsoleAccountAfterMutation(queryClient, { apiResult: user })
    },
    [databaseId, queryClient, teamId, updateTeamPrefs],
  )

  const save = useMutation({
    mutationFn: async (input: {
      name: string
      script: string
      level: MongoSavedScriptLevel
      /** Overwrite this saved script instead of adding one. */
      id?: string
    }): Promise<SavedMongoScript> => {
      const entry: SavedMongoScript = {
        id: input.id ?? randomUUID(),
        name: input.name.trim().slice(0, MAX_SAVED_MONGO_SCRIPT_NAME_LENGTH),
        script: input.script.trim(),
      }
      if (!entry.name) throw new Error('Name the script')
      if (!entry.script) throw new Error('The script is empty')
      if (entry.script.length > MAX_MONGO_SCRIPT_CHARS)
        throw new Error('The script is too large to save')
      await changeList(input.level, (list) => withScript(list, entry))
      return entry
    },
  })

  const remove = useMutation({
    mutationFn: async (input: { id: string; level: MongoSavedScriptLevel }) => {
      await changeList(input.level, (list) =>
        list.filter((item) => item.id !== input.id),
      )
    },
  })

  return {
    userScripts,
    teamScripts,
    hasTeamLevel: !!teamId,
    saveScript: save.mutateAsync,
    deleteScript: remove.mutateAsync,
    isSaving: save.isPending,
    isDeleting: remove.isPending,
  }
}

export type MongoSavedScriptsApi = ReturnType<typeof useMongoSavedScripts>

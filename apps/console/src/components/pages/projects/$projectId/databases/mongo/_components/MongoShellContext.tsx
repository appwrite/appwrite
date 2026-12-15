import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  useMongoShellState,
  type MongoSavedScriptLevel,
} from '@/lib/react-query/hooks/mongo-shell'
import type { MongoShellOutput, MongoShellStep } from '@/lib/mongo/shell'
import { mongoNav } from '@/lib/mongo-database-routes'
import { randomUUID } from '@/lib/random-uuid'
import { useT } from '@/lib/i18n/translate'
import {
  MAX_MONGO_SHELL_TAB_TITLE_LENGTH,
  MAX_MONGO_SHELL_TABS,
  type PersistedMongoShellState,
} from '@/lib/user-prefs-keys'

/** The result of one statement of a run. */
export type MongoShellBlock = {
  id: string
  /** The statement as written. */
  statement: string
  /** Where the statement starts in the script that ran. */
  offset: number
  /** The Run, Explain or Show more that produced it. */
  run: string
  ranAt: number
  durationMs?: number
  output?: MongoShellOutput
  error?: string
}

export type MongoShellTab = {
  id: string
  title: string
  script: string
  /** Results of the runs in this tab, oldest first. */
  blocks: MongoShellBlock[]
  /** The next page of the last cursor, which `it` shows. */
  more: MongoShellStep | null
  /** The saved script this tab came from, so saving updates it. */
  saved?: { id: string; level: MongoSavedScriptLevel; name: string }
}

export type MongoSidebarPanel = 'collections' | 'scripts' | 'history'

type MongoShellContextValue = {
  tabs: MongoShellTab[]
  activeTab: MongoShellTab
  panel: MongoSidebarPanel
  setPanel: (panel: MongoSidebarPanel) => void
  selectTab: (id: string) => void
  createTab: (script?: string) => void
  closeTab: (id: string) => void
  closeOtherTabs: (id: string) => void
  renameTab: (id: string, title: string) => void
  reorderTabs: (activeId: string, overId: string) => void
  updateTab: (
    id: string,
    change: (tab: MongoShellTab) => Partial<MongoShellTab>,
  ) => void
  /**
   * Show a script in the shell: in an empty tab when there is one, else in a
   * new one. At the tab limit it refuses rather than replace a script.
   */
  openScript: (input: {
    script: string
    title?: string
    saved?: MongoShellTab['saved']
  }) => void
}

const MongoShellContext = createContext<MongoShellContextValue | null>(null)

const SCRIPT_TITLE = 'Script'

function nextTitle(tabs: MongoShellTab[]): string {
  let highest = 0
  for (const tab of tabs) {
    if (!tab.title.startsWith(`${SCRIPT_TITLE} `)) continue
    const number = Number(tab.title.slice(SCRIPT_TITLE.length + 1))
    if (Number.isInteger(number) && number > highest) highest = number
  }
  return `${SCRIPT_TITLE} ${highest + 1}`
}

function newTab(
  tabs: MongoShellTab[],
  script = '',
  title?: string,
): MongoShellTab {
  return {
    id: randomUUID(),
    title: (title?.trim() || nextTitle(tabs)).slice(
      0,
      MAX_MONGO_SHELL_TAB_TITLE_LENGTH,
    ),
    script,
    blocks: [],
    more: null,
  }
}

type TabState = { tabs: MongoShellTab[]; activeTabId: string }

type OpenScriptInput = Parameters<MongoShellContextValue['openScript']>[0]

function isEmptyTab(tab: MongoShellTab): boolean {
  return !tab.script.trim() && tab.blocks.length === 0
}

/** The tabs with the script shown, or `null` when every tab is in use. */
function placeScript(
  prev: TabState,
  { script, title, saved }: OpenScriptInput,
): TabState | null {
  // A tab already showing this saved script just comes forward.
  const open = saved
    ? prev.tabs.find(
        (tab) => tab.saved?.id === saved.id && tab.saved.level === saved.level,
      )
    : undefined
  if (open) return { ...prev, activeTabId: open.id }
  // The active tab first, then any other tab nothing was written in.
  const current = prev.tabs.find((tab) => tab.id === prev.activeTabId)
  const empty =
    current && isEmptyTab(current) ? current : prev.tabs.find(isEmptyTab)
  if (empty) {
    return {
      tabs: prev.tabs.map((tab) =>
        tab.id === empty.id
          ? {
              ...tab,
              script,
              saved,
              title: (title?.trim() || tab.title).slice(
                0,
                MAX_MONGO_SHELL_TAB_TITLE_LENGTH,
              ),
            }
          : tab,
      ),
      activeTabId: empty.id,
    }
  }
  if (prev.tabs.length >= MAX_MONGO_SHELL_TABS) return null
  const tab = { ...newTab(prev.tabs, script, title), saved }
  return { tabs: [...prev.tabs, tab], activeTabId: tab.id }
}

function initialState(persisted: PersistedMongoShellState | null): TabState {
  if (persisted) {
    return {
      tabs: persisted.tabs.map((tab) => ({ ...tab, blocks: [], more: null })),
      activeTabId: persisted.activeTabId,
    }
  }
  const tab = newTab([])
  return { tabs: [tab], activeTabId: tab.id }
}

/**
 * Shell tabs and the sidebar panel of a database. It lives in the database
 * chrome, so tabs and their results stay while you move between collections.
 */
export function MongoShellProvider({
  projectId,
  databaseId,
  children,
}: {
  projectId: string
  databaseId: string
  children: ReactNode
}) {
  const t = useT()
  const navigate = useNavigate()
  const { account } = useAuth()
  const { readState, saveState } = useMongoShellState(databaseId, account)
  const [state, setState] = useState<TabState>(() => initialState(readState()))
  const [panel, setPanel] = useState<MongoSidebarPanel>('collections')
  const loadedRef = useRef(!!account)
  // The latest tabs, so openScript can refuse before it changes anything.
  const stateRef = useRef(state)
  useEffect(() => {
    stateRef.current = state
  }, [state])

  // The account can arrive after the first render; load its tabs once.
  useEffect(() => {
    if (loadedRef.current || !account) return
    loadedRef.current = true
    const persisted = readState()
    if (persisted) setState(initialState(persisted))
  }, [account, readState])

  useEffect(() => {
    if (!loadedRef.current) return
    saveState({
      tabs: state.tabs.map(({ id, title, script }) => ({ id, title, script })),
      activeTabId: state.activeTabId,
    })
  }, [saveState, state])

  const activeTab =
    state.tabs.find((tab) => tab.id === state.activeTabId) ?? state.tabs[0]

  const selectTab = useCallback((id: string) => {
    setState((prev) =>
      prev.tabs.some((tab) => tab.id === id)
        ? { ...prev, activeTabId: id }
        : prev,
    )
  }, [])

  const createTab = useCallback((script?: string) => {
    setState((prev) => {
      if (prev.tabs.length >= MAX_MONGO_SHELL_TABS) return prev
      const tab = newTab(prev.tabs, script)
      return { tabs: [...prev.tabs, tab], activeTabId: tab.id }
    })
  }, [])

  const closeTab = useCallback((id: string) => {
    setState((prev) => {
      const index = prev.tabs.findIndex((tab) => tab.id === id)
      if (index === -1) return prev
      const tabs = prev.tabs.filter((tab) => tab.id !== id)
      if (tabs.length === 0) {
        const tab = newTab([])
        return { tabs: [tab], activeTabId: tab.id }
      }
      const activeTabId =
        prev.activeTabId === id
          ? tabs[Math.min(index, tabs.length - 1)].id
          : prev.activeTabId
      return { tabs, activeTabId }
    })
  }, [])

  const closeOtherTabs = useCallback((id: string) => {
    setState((prev) => {
      const tab = prev.tabs.find((item) => item.id === id)
      return tab ? { tabs: [tab], activeTabId: tab.id } : prev
    })
  }, [])

  const renameTab = useCallback((id: string, title: string) => {
    const trimmed = title.trim().slice(0, MAX_MONGO_SHELL_TAB_TITLE_LENGTH)
    if (!trimmed) return
    setState((prev) => ({
      ...prev,
      tabs: prev.tabs.map((tab) =>
        tab.id === id ? { ...tab, title: trimmed } : tab,
      ),
    }))
  }, [])

  const reorderTabs = useCallback((activeId: string, overId: string) => {
    setState((prev) => {
      const from = prev.tabs.findIndex((tab) => tab.id === activeId)
      const to = prev.tabs.findIndex((tab) => tab.id === overId)
      if (from === -1 || to === -1 || from === to) return prev
      const tabs = [...prev.tabs]
      const [moved] = tabs.splice(from, 1)
      tabs.splice(to, 0, moved)
      return { ...prev, tabs }
    })
  }, [])

  const updateTab = useCallback(
    (id: string, change: (tab: MongoShellTab) => Partial<MongoShellTab>) => {
      setState((prev) => ({
        ...prev,
        tabs: prev.tabs.map((tab) =>
          tab.id === id ? { ...tab, ...change(tab) } : tab,
        ),
      }))
    },
    [],
  )

  const openScript = useCallback<MongoShellContextValue['openScript']>(
    (input) => {
      if (!placeScript(stateRef.current, input)) {
        toast.error(t('Close a tab to open another script.'))
        return
      }
      setState((prev) => placeScript(prev, input) ?? prev)
      void navigate(mongoNav({ projectId, databaseId }).shell())
    },
    [databaseId, navigate, projectId, t],
  )

  const value = useMemo<MongoShellContextValue>(
    () => ({
      tabs: state.tabs,
      activeTab,
      panel,
      setPanel,
      selectTab,
      createTab,
      closeTab,
      closeOtherTabs,
      renameTab,
      reorderTabs,
      updateTab,
      openScript,
    }),
    [
      activeTab,
      closeOtherTabs,
      closeTab,
      createTab,
      openScript,
      panel,
      renameTab,
      reorderTabs,
      selectTab,
      state.tabs,
      updateTab,
    ],
  )

  return (
    <MongoShellContext.Provider value={value}>
      {children}
    </MongoShellContext.Provider>
  )
}

export function useMongoShell(): MongoShellContextValue {
  const value = useContext(MongoShellContext)
  if (!value)
    throw new Error('useMongoShell must be used inside MongoShellProvider')
  return value
}

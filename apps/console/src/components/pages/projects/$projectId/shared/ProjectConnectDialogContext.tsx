import {
  lazy,
  Suspense,
  useCallback,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useConnectProjectTab } from '@/lib/react-query/hooks/auth'
import { DEFAULT_CONNECT_PROJECT_TAB_PREF } from '@/lib/user-prefs-keys'
import type { AIConnectPrefill } from './AIConnectSection'
import type { ConnectProjectTab } from './ConnectProject'
import {
  type ConnectDialogOptions,
  ProjectConnectDialogContext,
  useProjectConnectDialog,
} from './project-connect-dialog-context'

export { useProjectConnectDialog }

// The dialog carries every SDK snippet and the code highlighter, so it loads
// when it first opens and then stays mounted, so closing still animates.
const ConnectProject = lazy(() =>
  import('./ConnectProject').then((m) => ({ default: m.ConnectProject })),
)

export function ProjectConnectDialogProvider({
  projectId,
  children,
}: {
  projectId: string
  children: ReactNode
}) {
  const { account } = useAuth()
  const { tab: savedConnectTab, setTab: persistConnectTab } =
    useConnectProjectTab(account)
  const [open, setOpen] = useState(false)
  const [opened, setOpened] = useState(false)
  const [initialConnectTab, setInitialConnectTab] = useState<ConnectProjectTab>(
    DEFAULT_CONNECT_PROJECT_TAB_PREF,
  )
  const [aiPrefill, setAIPrefill] = useState<AIConnectPrefill | null>(null)

  const openConnect = useCallback(
    (tab?: ConnectProjectTab, options?: ConnectDialogOptions) => {
      const nextTab =
        tab ??
        (savedConnectTab as ConnectProjectTab) ??
        DEFAULT_CONNECT_PROJECT_TAB_PREF
      setInitialConnectTab(nextTab)
      persistConnectTab(nextTab)
      if (options?.aiModel) setAIPrefill({ model: options.aiModel })
      setOpened(true)
      setOpen(true)
    },
    [persistConnectTab, savedConnectTab],
  )

  // Mounts the dialog closed, so it opens at once.
  const prepareConnect = useCallback(() => setOpened(true), [])

  const value = useMemo(
    () => ({
      openConnect,
      prepareConnect,
      isOpen: open,
    }),
    [openConnect, prepareConnect, open],
  )

  return (
    <ProjectConnectDialogContext.Provider value={value}>
      {children}
      {opened ? (
        <Suspense fallback={null}>
          <ConnectProject
            open={open}
            onOpenChange={setOpen}
            projectId={projectId}
            initialConnectTab={initialConnectTab}
            aiPrefill={aiPrefill}
          />
        </Suspense>
      ) : null}
    </ProjectConnectDialogContext.Provider>
  )
}

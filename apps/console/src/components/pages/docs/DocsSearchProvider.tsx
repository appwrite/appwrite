'use client'

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useGlobalCommandShortcuts } from '@/lib/keyboard-shortcuts/use-global-command-shortcuts'
import { registerCommandCenterOpener } from '@/lib/command-center/opener-bridge'

type CommandCenterComponent =
  (typeof import('@/components/global/shared/CommandCenter'))['CommandCenter']

function loadCommandCenter(): Promise<CommandCenterComponent> {
  return import('@/components/global/shared/CommandCenter').then(
    (module) => module.CommandCenter,
  )
}

type DocsCommandCenterContextValue = {
  openDocsSearch: () => void
  closeDocsSearch: () => void
  isDocsSearchOpen: boolean
}

const DocsCommandCenterContext =
  createContext<DocsCommandCenterContextValue | null>(null)

export function useDocsSearchContext() {
  return useContext(DocsCommandCenterContext)
}

type DocsSearchProviderProps = {
  children: ReactNode
}

export function DocsSearchProvider({ children }: DocsSearchProviderProps) {
  const [commandCenterOpen, setCommandCenterOpen] = useState(false)
  const [commandCenterMounted, setCommandCenterMounted] = useState(false)
  const [CommandCenterImpl, setCommandCenterImpl] =
    useState<CommandCenterComponent | null>(null)
  const [initialSubPage, setInitialSubPage] = useState<string | null>(null)

  const openDocsSearch = useCallback(() => {
    setCommandCenterMounted(true)
    setInitialSubPage('docs')
    setCommandCenterOpen(true)
  }, [])

  const closeDocsSearch = useCallback(() => {
    setCommandCenterOpen(false)
    setInitialSubPage(null)
  }, [])

  const openShortcutsHelp = useCallback(() => {
    setCommandCenterMounted(true)
    setInitialSubPage('shortcuts')
    setCommandCenterOpen(true)
  }, [])

  useEffect(() => {
    return registerCommandCenterOpener((page) => {
      setCommandCenterMounted(true)
      setInitialSubPage(page)
      setCommandCenterOpen(true)
    })
  }, [])

  useEffect(() => {
    if (!commandCenterMounted || CommandCenterImpl) return
    let cancelled = false
    void loadCommandCenter().then((component) => {
      if (!cancelled) setCommandCenterImpl(() => component)
    })
    return () => {
      cancelled = true
    }
  }, [commandCenterMounted, CommandCenterImpl])

  useGlobalCommandShortcuts({
    commandCenterOpen,
    onOpenCommandCenter: openDocsSearch,
    onOpenShortcutsHelp: openShortcutsHelp,
  })

  const contextValue = useMemo<DocsCommandCenterContextValue>(
    () => ({
      openDocsSearch,
      closeDocsSearch,
      isDocsSearchOpen: commandCenterOpen,
    }),
    [openDocsSearch, closeDocsSearch, commandCenterOpen],
  )

  return (
    <DocsCommandCenterContext.Provider value={contextValue}>
      {children}
      {commandCenterMounted && CommandCenterImpl ? (
        <CommandCenterImpl
          context="docs"
          open={commandCenterOpen}
          onOpenChange={(open) => {
            if (open) setCommandCenterMounted(true)
            setCommandCenterOpen(open)
            if (!open) setInitialSubPage(null)
          }}
          initialSubPage={initialSubPage}
          onInitialSubPageConsumed={() => setInitialSubPage(null)}
        />
      ) : null}
    </DocsCommandCenterContext.Provider>
  )
}

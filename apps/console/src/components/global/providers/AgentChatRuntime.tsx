import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useLocation, useNavigate, useParams } from '@tanstack/react-router'
import { useProject } from '@/lib/react-query/hooks/projects'
import { consoleAccountQueryOptions } from '@/lib/react-query/hooks/console-account'
import {
  useAIChatActiveConversationId,
  useAIChatPanelOpen,
} from '@/lib/react-query/hooks/auth'
import { isClientQueryEnabled } from '@/lib/react-query/hooks/constants'
import { useConsoleRightPane } from '@/components/global/providers/ConsoleRightPaneContext'
import { useIsMarketingPage } from '@/hooks/use-is-marketing-page'
import { isConsoleRightPanePath } from '@/lib/docs/docs-preview-context'
import {
  agentIndexPath,
  isAgentPagePath,
  preferredOrganizationId,
} from '@/lib/assistant/agent-paths'
import { parseOrganizationIdFromPath } from '@/lib/organization-overview-prefetch'
import { resolvePostAuthOrganizationId } from '@/lib/ensure-personal-org'
import { AGENT_TOGGLE_SHORTCUT_COMBOS } from '@/lib/assistant/agent-shortcuts'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import {
  useAgentChatStateSetter,
  type AgentChatContextValue,
} from './AgentChatContext'

const AUTH_ROUTE_PATHNAMES = new Set([
  '/sign-in',
  '/sign-up',
  '/recovery',
  '/mfa',
  '/join',
  '/sign-out',
  '/verify-email',
])

export function isAgentBlockedPath(pathname: string): boolean {
  return AUTH_ROUTE_PATHNAMES.has(pathname)
}

function useAgentChatController(): AgentChatContextValue {
  const location = useLocation()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const params = useParams({ strict: false }) as {
    projectId?: string
    orgId?: string
  }
  const { project } = useProject(params.projectId)
  const { activeContent, showAgent, hideRightPane } = useConsoleRightPane()
  const isAgentBlocked = useMemo(
    () => isAgentBlockedPath(location.pathname),
    [location.pathname],
  )
  const isMarketingPage = useIsMarketingPage()
  const isConsolePath = useMemo(
    () => isConsoleRightPanePath(location.pathname),
    [location.pathname],
  )
  const onAgentPage = useMemo(
    () => isAgentPagePath(location.pathname),
    [location.pathname],
  )
  const { data: account } = useQuery({
    ...consoleAccountQueryOptions(),
    enabled: !isAgentBlocked && isClientQueryEnabled,
  })
  const { isOpen, setIsOpen } = useAIChatPanelOpen(account)
  const { activeConversationId, setActiveConversationId } =
    useAIChatActiveConversationId(account)
  const hasRestoredOpenPrefRef = useRef(false)
  const pendingCreateAgentRef = useRef(false)
  const [pendingCreateAgentTick, setPendingCreateAgentTick] = useState(0)

  const resolveAgentOrgId = useCallback(async (): Promise<string | null> => {
    const fromRoute =
      params.orgId?.trim() ||
      parseOrganizationIdFromPath(location.pathname) ||
      project?.teamId?.trim() ||
      preferredOrganizationId(
        (account as { prefs?: Record<string, unknown> } | undefined)?.prefs,
      )
    if (fromRoute) return fromRoute
    if (!account) return null
    try {
      return await resolvePostAuthOrganizationId(account, queryClient)
    } catch {
      return null
    }
  }, [
    account,
    location.pathname,
    params.orgId,
    project?.teamId,
    queryClient,
  ])

  const navigateToAgentPage = useCallback(
    async (hrefForOrg?: (orgId: string) => string) => {
      const orgId = await resolveAgentOrgId()
      if (!orgId) return
      const path = hrefForOrg ? hrefForOrg(orgId) : agentIndexPath(orgId)
      void navigate({ to: path as never })
    },
    [navigate, resolveAgentOrgId],
  )

  const openChat = useCallback(() => {
    if (isAgentBlocked || isMarketingPage) return
    if (onAgentPage) return
    if (!isConsolePath) {
      // Header is visible on some console routes where the docked pane is not
      // (e.g. `/`). Open the full agent surface instead of silently no-oping.
      void navigateToAgentPage()
      return
    }
    showAgent()
    setIsOpen(true)
  }, [
    isAgentBlocked,
    isConsolePath,
    isMarketingPage,
    navigateToAgentPage,
    onAgentPage,
    setIsOpen,
    showAgent,
  ])

  const closeChat = useCallback(() => {
    setIsOpen(false)
    hideRightPane()
  }, [hideRightPane, setIsOpen])

  const toggleChat = useCallback(() => {
    if (isAgentBlocked || isMarketingPage) return
    if (onAgentPage) return
    if (!isConsolePath) {
      openChat()
      return
    }
    if (activeContent === 'agent') {
      closeChat()
      return
    }
    openChat()
  }, [
    activeContent,
    closeChat,
    isAgentBlocked,
    isConsolePath,
    isMarketingPage,
    onAgentPage,
    openChat,
  ])

  const onToggleAgentShortcut = useCallback(() => {
    toggleChat()
  }, [toggleChat])

  useKeyboardShortcut(AGENT_TOGGLE_SHORTCUT_COMBOS[0], onToggleAgentShortcut, {
    enabled: true,
    ignoreInputs: false,
    capture: true,
  })
  useKeyboardShortcut(AGENT_TOGGLE_SHORTCUT_COMBOS[1], onToggleAgentShortcut, {
    enabled: true,
    ignoreInputs: false,
    capture: true,
  })

  const consumePendingCreateAgent = useCallback(() => {
    if (!pendingCreateAgentRef.current) return false
    pendingCreateAgentRef.current = false
    return true
  }, [])

  const requestCreateAgent = useCallback(() => {
    if (isAgentBlocked || isMarketingPage) return
    pendingCreateAgentRef.current = true
    setPendingCreateAgentTick((tick) => tick + 1)
    if (onAgentPage) {
      return
    }
    // Always use the dedicated agent surface for "New Agent" from the header.
    setIsOpen(false)
    hideRightPane()
    void navigateToAgentPage()
  }, [
    hideRightPane,
    isAgentBlocked,
    isMarketingPage,
    navigateToAgentPage,
    onAgentPage,
    setIsOpen,
  ])

  useEffect(() => {
    if (onAgentPage || !isConsolePath || isMarketingPage) {
      if (isOpen) {
        setIsOpen(false)
      }
      if (activeContent === 'agent') {
        hideRightPane()
      }
    }
  }, [
    activeContent,
    hideRightPane,
    isConsolePath,
    isMarketingPage,
    isOpen,
    onAgentPage,
    setIsOpen,
  ])

  useEffect(() => {
    if (isAgentBlocked && isOpen) {
      setIsOpen(false)
      hideRightPane()
    }
  }, [hideRightPane, isAgentBlocked, isOpen, setIsOpen])

  useEffect(() => {
    if (hasRestoredOpenPrefRef.current || !account || isAgentBlocked || !isOpen) {
      return
    }
    hasRestoredOpenPrefRef.current = true
    showAgent()
  }, [account, isAgentBlocked, isOpen, showAgent])

  return useMemo(
    () => ({
      isOpen,
      activeConversationId,
      openChat,
      closeChat,
      toggleChat,
      setActiveConversationId,
      requestCreateAgent,
      pendingCreateAgentTick,
      consumePendingCreateAgent,
    }),
    [
      isOpen,
      activeConversationId,
      openChat,
      closeChat,
      toggleChat,
      setActiveConversationId,
      requestCreateAgent,
      pendingCreateAgentTick,
      consumePendingCreateAgent,
    ],
  )
}

/**
 * Sibling runtime mounted on Console routes to hydrate `AgentChatStateProvider`
 * with live preferences, keyboard shortcuts, and pane controls.
 */
export function AgentChatRuntime() {
  const setController = useAgentChatStateSetter()
  const value = useAgentChatController()

  useEffect(() => {
    setController?.(value)
  }, [setController, value])

  useEffect(() => {
    return () => {
      setController?.(null)
    }
  }, [setController])

  return null
}

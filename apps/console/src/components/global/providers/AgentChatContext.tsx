import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from 'react'

export interface AgentChatContextValue {
  isOpen: boolean
  activeConversationId: string | null
  openChat: () => void
  closeChat: () => void
  toggleChat: () => void
  setActiveConversationId: (conversationId: string | null) => void
  /**
   * Open the agent surface (pane or org agent page) and create a new agent conversation.
   * Safe to call from the header create menu before the panel is mounted.
   */
  requestCreateAgent: () => void
  /** Monotonic tick; AgentPanelContent watches this to run a pending create. */
  pendingCreateAgentTick: number
  /** Returns true once if a create was requested; clears the pending flag. */
  consumePendingCreateAgent: () => boolean
}

const NOOP_AGENT_CHAT_VALUE: AgentChatContextValue = {
  isOpen: false,
  activeConversationId: null,
  openChat: () => {},
  closeChat: () => {},
  toggleChat: () => {},
  setActiveConversationId: () => {},
  requestCreateAgent: () => {},
  pendingCreateAgentTick: 0,
  consumePendingCreateAgent: () => false,
}

const AgentChatContext = createContext<AgentChatContextValue | null>(null)
const AgentChatStateSetterContext = createContext<
  ((next: AgentChatContextValue | null) => void) | null
>(null)

/**
 * Lightweight root context shell for Agent Chat. Keeps marketing, blog, and
 * docs pages free of the Agent runtime, Console SDK, and chat UI while letting
 * the lazy-mounted Console `AgentChatRuntime` hydrate live state into the
 * exact same context on Console routes.
 */
export function AgentChatStateProvider({ children }: { children: ReactNode }) {
  const [liveValue, setLiveValue] = useState<AgentChatContextValue | null>(null)
  const setController = useCallback((next: AgentChatContextValue | null) => {
    setLiveValue(next)
  }, [])
  const value = useMemo(
    () => liveValue ?? NOOP_AGENT_CHAT_VALUE,
    [liveValue],
  )

  return (
    <AgentChatStateSetterContext.Provider value={setController}>
      <AgentChatContext.Provider value={value}>
        {children}
      </AgentChatContext.Provider>
    </AgentChatStateSetterContext.Provider>
  )
}

export function useAgentChatStateSetter() {
  return useContext(AgentChatStateSetterContext)
}

export function useAgentChat(): AgentChatContextValue {
  return useContext(AgentChatContext) ?? NOOP_AGENT_CHAT_VALUE
}

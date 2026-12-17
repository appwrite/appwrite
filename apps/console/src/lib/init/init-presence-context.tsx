import {
  createContext,
  useContext,
  useMemo,
  type ReactNode,
} from 'react'
import { useInitOnlinePresence } from '@/lib/init/use-init-online-presence'
import type { InitOnlinePresenceState, InitParticipantStatus } from '@/lib/init/use-init-online-presence'
import type { LaunchEventDayView, LaunchEvent } from '@/lib/init/types'

export type { InitParticipantStatus }

export type InitPresenceActivityControls = {
  setBaselineActivity: (activity: string) => void
  setTransientActivity: (activity: string | null) => void
  setPriorityActivity: (activity: string | null) => void
}

type InitPresenceContextValue = InitOnlinePresenceState &
  InitPresenceActivityControls

const InitPresenceContext = createContext<InitPresenceContextValue | null>(null)

const NOOP_ACTIVITY_CONTROLS: InitPresenceActivityControls = {
  setBaselineActivity: () => undefined,
  setTransientActivity: () => undefined,
  setPriorityActivity: () => undefined,
}

/**
 * The setters never change, so components that only report activity (schedule
 * rows, cards, the hero) read them here and skip re-rendering on every presence update.
 */
const InitPresenceActivityContext =
  createContext<InitPresenceActivityControls>(NOOP_ACTIVITY_CONTROLS)

export function InitPresenceProvider({
  event,
  enabled,
  children,
}: {
  event: LaunchEvent<LaunchEventDayView>
  enabled: boolean
  children: ReactNode
}) {
  const presence = useInitOnlinePresence(event, { enabled })

  const value = useMemo(
    (): InitPresenceContextValue => ({
      onlineUsers: presence.onlineUsers,
      recentlyOnlineUsers: presence.recentlyOnlineUsers,
      onlineCount: presence.onlineCount,
      hiddenOnlineCount: presence.hiddenOnlineCount,
      onlineCountCapped: presence.onlineCountCapped,
      othersOnlineCount: presence.othersOnlineCount,
      onlineThemeCounts: presence.onlineThemeCounts,
      communityCountries: presence.communityCountries,
      communityDeveloperCount: presence.communityDeveloperCount,
      isReady: presence.isReady,
      participantStatus: presence.participantStatus,
      isParticipantStatusUpdating: presence.isParticipantStatusUpdating,
      setParticipantStatus: presence.setParticipantStatus,
      identityHiddenByDefault: presence.identityHiddenByDefault,
      identityVisible: presence.identityVisible,
      isIdentityVisibleUpdating: presence.isIdentityVisibleUpdating,
      setIdentityVisible: presence.setIdentityVisible,
      selfPresenceMapKey: presence.selfPresenceMapKey,
      setBaselineActivity: presence.setBaselineActivity,
      setTransientActivity: presence.setTransientActivity,
      setPriorityActivity: presence.setPriorityActivity,
      syncPresenceTheme: presence.syncPresenceTheme,
    }),
    [presence],
  )

  const { setBaselineActivity, setTransientActivity, setPriorityActivity } = presence
  const activity = useMemo(
    (): InitPresenceActivityControls => ({
      setBaselineActivity,
      setTransientActivity,
      setPriorityActivity,
    }),
    [setBaselineActivity, setTransientActivity, setPriorityActivity],
  )

  return (
    <InitPresenceActivityContext.Provider value={activity}>
      <InitPresenceContext.Provider value={value}>{children}</InitPresenceContext.Provider>
    </InitPresenceActivityContext.Provider>
  )
}

export function useInitPresence(): InitPresenceContextValue {
  const context = useContext(InitPresenceContext)
  if (!context) {
    return {
      onlineUsers: [],
      recentlyOnlineUsers: [],
      onlineCount: 0,
      hiddenOnlineCount: 0,
      onlineCountCapped: false,
      othersOnlineCount: 0,
      onlineThemeCounts: { light: 0, dark: 0 },
      communityCountries: [],
      communityDeveloperCount: 0,
      isReady: false,
      participantStatus: 'online',
      isParticipantStatusUpdating: false,
      setParticipantStatus: async () => undefined,
      identityHiddenByDefault: false,
      identityVisible: true,
      isIdentityVisibleUpdating: false,
      setIdentityVisible: async () => undefined,
      selfPresenceMapKey: null,
      setBaselineActivity: () => undefined,
      setTransientActivity: () => undefined,
      setPriorityActivity: () => undefined,
      syncPresenceTheme: async () => undefined,
    }
  }
  return context
}

export function useInitPresenceActivity(): InitPresenceActivityControls {
  return useContext(InitPresenceActivityContext)
}

import {
  Fragment,
  useMemo,
  useState,
  useEffect,
  useRef,
  type CSSProperties,
  type ReactNode,
} from 'react'
import { useQuery } from '@tanstack/react-query'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { CommandCenter } from '@/components/global/shared/CommandCenter'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS } from '@/lib/keyboard-shortcuts/use-global-command-shortcuts'
import { useDebugOverrides } from '@/lib/debug-overrides'
import { isPreLaunchModeEnabled } from '@/lib/pre-launch'
import { getActiveLaunchEvent } from '@/lib/init/events'
import { resolveInitBrowseDisplayCurrentDay } from '@/lib/init/init-event-browse'
import { applyInitEventVisibility } from '@/lib/init/event-visibility'
import { Route } from '@/routes/_public/init'
import { useInitLiveClock } from '@/lib/init/use-init-live-clock'
import { useInitOffscreenLoops } from '@/lib/init/use-init-offscreen-loops'
import { getLaunchWeekLastDay, isLaunchEventDayLocked } from '@/lib/init/types'
import {
  InitPresenceProvider,
  useInitPresence,
} from '@/lib/init/init-presence-context'
import { scrollToInitDayFromHash } from '@/lib/init/scroll-to-day-card'
import { hasLikelyConsoleSession } from '@/lib/console-account-get'
import { useT } from '@/lib/i18n/translate'
import { consoleAccountQueryOptions } from '@/lib/react-query/hooks/auth'
import { cn } from '@/lib/utils'
import { EventHero } from './_components/EventHero'
import { Init5EventHero } from './_components/Init5EventHero'
import { EventSchedule } from './_components/EventSchedule'
import { InitTicketSection } from './_components/InitTicketSection'
import { GiveawayPromoCard } from './_components/GiveawayPromoCard'
import { GetInvolvedCards } from './_components/GetInvolvedCards'
import { InitPrizesSection } from './_components/InitPrizesSection'
import { InitPageCredits } from './_components/InitPageCredits'
import { InitEventsBrowse } from './_components/InitEventsBrowse'
import { InitGlobalCommunitySection } from './_components/InitGlobalCommunitySection'
import { InitPresenceBaselineSync } from './_components/InitPresenceBaselineSync'
import { useInitCommunityGlobeData } from '@/lib/init/use-init-community-globe-data'
import { InitGiveawayRaffleConfetti } from './_components/InitGiveawayRaffleConfetti'
import { InitReactionConfetti } from './_components/InitReactionConfetti'
import {
  InitGiveawayRaffleProvider,
  useInitGiveawayRaffleContext,
} from './_components/init-giveaway-raffle-context'
import { LiveBannerBar } from './_components/LiveBannerBar'
import { InitRecapBanner } from './_components/InitRecapBanner'
import { InitRecapIntro } from './_components/InitRecapIntro'
import { DayDetailCard } from './_components/DayDetailCard'
import { InitAmaCard } from './_components/InitAmaCard'
import { LockedDayDetailCard } from './_components/LockedDayDetailCard'
import { InitReleaseAvailabilityStage } from './_components/InitReleaseAvailabilityStage'
import { EventSchedulePanel } from './_components/EventSchedulePanel'
import { OnlineUsersNav, hasOnlineUsersNav } from './_components/OnlineUsersNav'
import { InitTicketVideoRecordingProvider } from '@/lib/init/init-ticket-video-recording-context'
import {
  INIT_TICKET_VIDEO_DOT_PATTERN_CLASS,
  INIT_TICKET_VIDEO_SURFACE_CLASS,
} from '@/lib/init/ticket-video-capture'

import type { Models } from '@appwrite.io/console'
import type { InitDisplayEvent } from '@/lib/init/types'

/** Launch weeks that wear the hero's light: day card borders, the globe. */
const ELECTRIC_EVENT_IDS = new Set(['init-nov-2026'])

/**
 * Merges live presence into the event for the parts that show who is online.
 * Only this subtree re-renders on presence updates (heartbeats, hovers), not
 * the schedule, day cards, tickets and prizes.
 */
function InitPresenceEvent({
  baseEvent,
  children,
}: {
  baseEvent: InitDisplayEvent
  children: (event: InitDisplayEvent) => ReactNode
}) {
  const presence = useInitPresence()
  const event = useMemo(() => {
    if (!baseEvent.presenceEnabled) {
      return baseEvent
    }
    return {
      ...baseEvent,
      onlineUsers: presence.onlineUsers,
      recentlyOnlineUsers: presence.recentlyOnlineUsers,
      onlineCount: presence.onlineCount,
      hiddenOnlineCount: presence.hiddenOnlineCount,
      onlineCountCapped: presence.onlineCountCapped,
      othersOnlineCount: presence.othersOnlineCount,
    }
  }, [baseEvent, presence])

  return children(event)
}

function InitCommunityGlobeSection({
  baseEvent,
  isAuthenticated,
}: {
  baseEvent: InitDisplayEvent
  isAuthenticated: boolean
}) {
  const communityGlobe = useInitCommunityGlobeData(baseEvent, { enabled: true })

  return (
    <InitGlobalCommunitySection
      electric={ELECTRIC_EVENT_IDS.has(baseEvent.id)}
      countries={communityGlobe.countries}
      developerCount={communityGlobe.developerCount}
      developerCountCapped={communityGlobe.developerCountCapped}
      isLive={communityGlobe.isLive}
      isAuthenticated={isAuthenticated}
    />
  )
}

function InitPageContent({
  baseEvent,
  account,
}: {
  baseEvent: InitDisplayEvent
  account?: Models.User | null
}) {
  const [commandCenterOpen, setCommandCenterOpen] = useState(false)
  const [onlineNavOpen, setOnlineNavOpen] = useState(false)
  const preLaunch = isPreLaunchModeEnabled()
  const raffle = useInitGiveawayRaffleContext()
  useInitOffscreenLoops()
  // Presence fields are merged in only where they are shown; see InitPresenceEvent.
  const event = baseEvent

  useKeyboardShortcut(
    'meta+k',
    () => {
      if (!preLaunch) setCommandCenterOpen(true)
    },
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )
  useKeyboardShortcut(
    'control+k',
    () => {
      if (!preLaunch) setCommandCenterOpen(true)
    },
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )

  useEffect(() => {
    const frame = requestAnimationFrame(() => scrollToInitDayFromHash())
    return () => cancelAnimationFrame(frame)
  }, [event.days.length])

  // The Reddit AMA after the launch week; "One more thing" does not move it.
  const lastLaunchDay = getLaunchWeekLastDay(event.days)
  const amaItems = event.schedule.filter(
    (item) => item.platform === 'reddit' && item.day > lastLaunchDay,
  )

  const showOnlineNav =
    !event.isRecapMode &&
    hasOnlineUsersNav(event, {
      presenceEnabled: baseEvent.presenceEnabled,
    })

  return (
    <>
      {baseEvent.presenceEnabled && !baseEvent.isRecapMode && account ? (
        <InitPresenceBaselineSync event={baseEvent} />
      ) : null}
      <ConsoleLayout
        header={{
          onCommandCenterOpen: preLaunch
            ? undefined
            : () => setCommandCenterOpen(true),
        }}
        leftSidebar={
          showOnlineNav
            ? {
                mobileOpen: onlineNavOpen,
                onMobileClose: () => setOnlineNavOpen(false),
                onMenuClick: () => setOnlineNavOpen(true),
                content: (
                  <InitPresenceEvent baseEvent={baseEvent}>
                    {(presenceEvent) => (
                      <OnlineUsersNav
                        event={presenceEvent}
                        showPanel
                        mobileOpen={onlineNavOpen}
                        onMobileClose={() => setOnlineNavOpen(false)}
                      />
                    )}
                  </InitPresenceEvent>
                ),
              }
            : undefined
        }
        showFooter
      >
        <InitTicketVideoRecordingProvider>
          {event.isRecapMode ? (
            <InitRecapBanner event={event} />
          ) : event.liveBanner ? (
            <LiveBannerBar liveBanner={event.liveBanner} />
          ) : null}

          <InitPresenceEvent baseEvent={baseEvent}>
            {(presenceEvent) =>
              event.id === 'init-nov-2026' ? (
                <Init5EventHero
                  event={presenceEvent}
                  liveBanner={event.liveBanner}
                />
              ) : (
                <EventHero
                  event={presenceEvent}
                  liveBanner={event.liveBanner}
                />
              )
            }
          </InitPresenceEvent>

          <div className="mx-auto w-full max-w-7xl px-4 pb-8 pt-8 sm:px-6">
            <EventSchedule event={event} fullWidth />
          </div>

          <div className="border-t border-border" aria-hidden />

          <div
            className={cn(
              'relative overflow-hidden',
              INIT_TICKET_VIDEO_SURFACE_CLASS,
            )}
          >
            <div
              className={cn(
                'pointer-events-none absolute inset-0',
                INIT_TICKET_VIDEO_DOT_PATTERN_CLASS,
              )}
              aria-hidden
            />
            <div className="relative z-10 mx-auto w-full max-w-7xl px-4 pb-4 pt-2 sm:px-6 sm:pb-6">
              <InitTicketSection event={event} account={account} />
            </div>
          </div>

          <div className="border-t border-border" aria-hidden />

          <div className="mx-auto w-full max-w-7xl space-y-8 px-4 pb-8 pt-8 sm:px-6 sm:pb-10">
            <InitRecapIntro event={event} />

            <div className="grid grid-cols-1 gap-8 lg:grid-cols-[minmax(0,1fr)_320px] xl:grid-cols-[minmax(0,1fr)_360px]">
              <div className="space-y-6">
                {event.days.map((day) => {
                  // The AMA after the week has its own card below.
                  const dayItems = event.schedule.filter(
                    (item) => item.day === day.day && !amaItems.includes(item),
                  )
                  const card = isLaunchEventDayLocked(day) ? (
                    <LockedDayDetailCard
                      day={day}
                      event={event}
                      currentDay={event.currentDay}
                    />
                  ) : (
                    <DayDetailCard
                      event={event}
                      day={day}
                      scheduleItems={dayItems}
                      currentDay={event.currentDay}
                      isRecapMode={event.isRecapMode}
                    />
                  )
                  // Init 5's revealed days wear the hero's electric border: a
                  // comet of light circling each card, every card on its own
                  // beat. Days still locked keep the plain border.
                  return ELECTRIC_EVENT_IDS.has(event.id) &&
                    !isLaunchEventDayLocked(day) ? (
                    <div
                      key={day.day}
                      className="init5-light-frame rounded-xl"
                      style={
                        {
                          '--init5-trail-duration': `${8 + (day.day % 3)}s`,
                          '--init5-trail-delay': `${-day.day * 2.3}s`,
                        } as CSSProperties
                      }
                    >
                      {card}
                      <span aria-hidden className="init5-light-halo" />
                    </div>
                  ) : (
                    <Fragment key={day.day}>{card}</Fragment>
                  )
                })}
                <InitAmaCard
                  event={event}
                  items={amaItems}
                  isRecapMode={event.isRecapMode}
                />
              </div>
              <div className="flex flex-col gap-6 lg:sticky lg:top-20 lg:self-start">
                <EventSchedulePanel event={event} embedded />
                {event.giveaway && !event.isRecapMode ? (
                  <GiveawayPromoCard giveaway={event.giveaway} />
                ) : null}
              </div>
            </div>
          </div>

          <InitReleaseAvailabilityStage event={event} />

          <InitPrizesSection event={event} />

          {event.presenceEnabled && !event.isRecapMode ? (
            <InitCommunityGlobeSection
              baseEvent={baseEvent}
              isAuthenticated={Boolean(account)}
            />
          ) : null}

          <div className="mx-auto w-full max-w-7xl space-y-8 px-4 pb-8 pt-8 sm:px-6 sm:pb-10">
            <GetInvolvedCards event={event} account={account} />

            <InitEventsBrowse activeEventId={event.id} />

            <InitPageCredits
              showPresenceCredit={Boolean(event.presenceEnabled && account)}
            />
          </div>
        </InitTicketVideoRecordingProvider>
      </ConsoleLayout>

      {event.presenceEnabled && account && !event.isRecapMode ? (
        <>
          <InitPresenceEvent baseEvent={baseEvent}>
            {(presenceEvent) => (
              <InitReactionConfetti onlineUsers={presenceEvent.onlineUsers} />
            )}
          </InitPresenceEvent>
          {raffle ? (
            <InitGiveawayRaffleConfetti pulse={raffle.raffleWinnerPulse} />
          ) : null}
        </>
      ) : null}

      {preLaunch ? null : (
        <CommandCenter
          open={commandCenterOpen}
          onOpenChange={setCommandCenterOpen}
          context="account"
        />
      )}
    </>
  )
}

export function View() {
  const { event: browseEventSlug } = Route.useSearch()
  const { mockInitCurrentDay, mockInitActiveEventId } = useDebugOverrides()
  const nowMs = useInitLiveClock(mockInitCurrentDay)
  const baseEvent = useMemo(() => {
    const active = getActiveLaunchEvent(new Date(), {
      browseEventSlug,
      activeEventId: mockInitActiveEventId,
    })
    if (!active) return undefined
    const displayCurrentDay = resolveInitBrowseDisplayCurrentDay(
      active,
      mockInitCurrentDay,
    )
    return applyInitEventVisibility(active, {
      currentDay: displayCurrentDay,
      nowMs,
    })
  }, [browseEventSlug, mockInitActiveEventId, mockInitCurrentDay, nowMs])

  const browseKeyRef = useRef<string | null>(null)
  useEffect(() => {
    const browseKey = `${browseEventSlug ?? ''}:${mockInitActiveEventId ?? ''}`
    if (browseKeyRef.current === null) {
      browseKeyRef.current = browseKey
      return
    }
    if (browseKeyRef.current === browseKey) return
    browseKeyRef.current = browseKey
    window.scrollTo({ top: 0, behavior: 'auto' })
  }, [browseEventSlug, mockInitActiveEventId])

  const {
    data: account,
    isSuccess: isAccountSuccess,
    isError: isAccountError,
  } = useQuery(consoleAccountQueryOptions())
  // No session: treat as ready immediately so guest ticket / presence UI are not
  // blocked on an account query that can remain pending after cache purge.
  const isAccountReady =
    isAccountSuccess || isAccountError || !hasLikelyConsoleSession()

  if (!baseEvent) {
    return <InitEmptyState />
  }

  return (
    <InitPresenceProvider
      event={baseEvent}
      enabled={Boolean(
        baseEvent.presenceEnabled && !baseEvent.isRecapMode && isAccountReady,
      )}
    >
      <InitGiveawayRaffleProvider event={baseEvent}>
        <InitPageContent baseEvent={baseEvent} account={account} />
      </InitGiveawayRaffleProvider>
    </InitPresenceProvider>
  )
}

function InitEmptyState() {
  const t = useT()
  const [commandCenterOpen, setCommandCenterOpen] = useState(false)
  const preLaunch = isPreLaunchModeEnabled()

  return (
    <>
      <ConsoleLayout
        header={{
          onCommandCenterOpen: preLaunch
            ? undefined
            : () => setCommandCenterOpen(true),
        }}
        showFooter
      >
        <div className="mx-auto flex w-full max-w-7xl flex-col items-center justify-center px-4 py-24 sm:px-6">
          <p className="text-[15px] font-semibold text-foreground">
            {t('No launch events scheduled')}
          </p>
          <p className="mt-2 text-[13px] text-muted-foreground">
            {t('Check back soon for the next Appwrite product launch week.')}
          </p>
        </div>
      </ConsoleLayout>

      {preLaunch ? null : (
        <CommandCenter
          open={commandCenterOpen}
          onOpenChange={setCommandCenterOpen}
          context="account"
        />
      )}
    </>
  )
}

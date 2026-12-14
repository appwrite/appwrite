import {
  INIT_PRESENCE_ACTIVITY_LEFT,
  INIT_PRESENCE_ACTIVITY_OFFLINE,
  INIT_PRESENCE_ACTIVITY_ON_INIT,
  buildInitCheckingScheduleActivity,
  buildInitCustomizingTicketActivity,
  buildInitExploringActivity,
  buildInitExploringGlobeActivity,
  buildInitPlayingWithJoolActivity,
  buildInitReadingDayActivity,
  buildInitRecordingTicketActivity,
  buildInitRunningGiveawayRaffleActivity,
  buildInitRunningGrandPrizeRevealActivity,
  buildInitSpinningGiveawayRaffleActivity,
  buildInitSwitchingThemeActivity,
  buildInitViewingDayActivity,
  buildInitViewingDailyPrizeActivity,
  buildInitViewingGrandPrizeActivity,
  buildInitViewingTicketActivity,
  getAllInitWaitingActivities,
  getInitNamedDayWaitingActivities,
} from '@/lib/init/init-presence-activity'
import { INIT_REACTIONS, getInitReactionActivity } from '@/lib/init/reactions'
import {
  isLaunchEventDayLocked,
  type LaunchEventDayView,
  type LaunchEvent,
} from '@/lib/init/types'

/** Exact activity strings the Init UI may show for a given event. */
export function buildInitPresenceActivityAllowlist(
  event: LaunchEvent<LaunchEventDayView>,
): ReadonlySet<string> {
  const allowed = new Set<string>([
    INIT_PRESENCE_ACTIVITY_ON_INIT,
    INIT_PRESENCE_ACTIVITY_LEFT,
    INIT_PRESENCE_ACTIVITY_OFFLINE,
    buildInitViewingTicketActivity(),
    buildInitCustomizingTicketActivity(),
    buildInitRecordingTicketActivity(),
    buildInitCheckingScheduleActivity(),
    buildInitPlayingWithJoolActivity(),
    buildInitExploringGlobeActivity(),
    buildInitSwitchingThemeActivity('light'),
    buildInitSwitchingThemeActivity('dark'),
  ])

  for (const reaction of INIT_REACTIONS) {
    allowed.add(reaction.activity)
  }

  for (const item of event.getInvolved) {
    allowed.add(buildInitExploringActivity(item.title))
  }

  if (event.prizes?.sectionTitle) {
    allowed.add(buildInitExploringActivity(event.prizes.sectionTitle))
  }

  allowed.add(buildInitExploringActivity('Ways to get involved'))
  allowed.add(buildInitExploringActivity('Keep exploring'))

  if (event.prizes) {
    for (const giveaway of event.prizes.dailyGiveaways) {
      allowed.add(
        buildInitViewingDailyPrizeActivity(giveaway),
      )
      allowed.add(buildInitRunningGiveawayRaffleActivity(giveaway.day))
    }
    allowed.add(buildInitViewingGrandPrizeActivity(event.prizes.grandPrize))
    allowed.add(buildInitRunningGrandPrizeRevealActivity())
    allowed.add(buildInitSpinningGiveawayRaffleActivity())
  }

  for (const day of event.days) {
    if (isLaunchEventDayLocked(day)) continue
    allowed.add(buildInitViewingDayActivity(day.day, day.title, day.label))
    allowed.add(
      buildInitReadingDayActivity(day.day, {
        title: day.title,
        label: day.label,
      }),
    )
    allowed.add(buildInitCheckingScheduleActivity(day.day))
    if (day.label) {
      for (const activity of getInitNamedDayWaitingActivities(day.label)) {
        allowed.add(activity)
      }
    }
  }

  for (const activity of getAllInitWaitingActivities(
    event.days.reduce((max, day) => Math.max(max, day.day), 0),
  )) {
    allowed.add(activity)
  }

  return allowed
}

function normalizeInitPresenceActivity(activity: string): string {
  const trimmed = activity.trim()
  const legacyMatch = trimmed.match(/^Reacting:\s*(.+)$/)
  if (!legacyMatch) return trimmed

  const reactionActivity = getInitReactionActivity(legacyMatch[1].trim())
  return reactionActivity ?? trimmed
}

export function isAllowedInitPresenceActivity(
  activity: string,
  allowlist: ReadonlySet<string>,
): boolean {
  const normalized = normalizeInitPresenceActivity(activity)
  if (!normalized) return false
  return allowlist.has(normalized)
}

export function sanitizeInitPresenceActivity(
  activity: string | undefined | null,
  allowlist: ReadonlySet<string>,
): string {
  if (!activity) return INIT_PRESENCE_ACTIVITY_ON_INIT
  const normalized = normalizeInitPresenceActivity(activity)
  if (!isAllowedInitPresenceActivity(normalized, allowlist)) {
    return INIT_PRESENCE_ACTIVITY_ON_INIT
  }
  return normalized
}

import { getActiveLaunchEvent, LAUNCH_EVENTS } from './events'
import {
  formatInitEventDebugLabel,
  isKnownLaunchEventId,
} from './init-event-catalog'

/** Production default featured Init event (Init 5). */
export const DEFAULT_FEATURED_INIT_EVENT_ID = 'init-nov-2026'

export { isKnownLaunchEventId }

/** The event the Init debug menu simulates: the override, else production's pick. */
export function getMockInitActiveEvent(id: string | null) {
  return getActiveLaunchEvent(new Date(), { activeEventId: id })
}

export function formatMockInitActiveEventLabel(id: string | null): string {
  if (!id) return 'Production default (Init 5 featured)'
  const event = LAUNCH_EVENTS.find((entry) => entry.id === id)
  return formatInitEventDebugLabel(id, event?.dateRangeLabel)
}

export function listInitActiveEventDebugOptions(): Array<{
  id: string | null
  label: string
}> {
  return [
    { id: null, label: 'Production default (Init 5 featured)' },
    ...LAUNCH_EVENTS.map((event) => ({
      id: event.id,
      label: formatInitEventDebugLabel(event.id, event.dateRangeLabel),
    })),
  ]
}

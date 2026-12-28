import type { ProjectRequestsChartOverview } from '@/lib/usage/requests-events'

/**
 * The last requests sparkline each organization project card showed, kept in
 * this browser.
 *
 * Usage is read from each project's own region, so cards for far regions fill
 * in seconds after the list paints. On the next load a card shows the line it
 * had last time while the fresh one is on its way.
 */
export const PROJECT_LIST_REQUESTS_STORAGE_KEY = 'console.projectListRequests'

/** The cards chart the last 24 hours; an older line is another day. */
const MAX_AGE_MS = 24 * 60 * 60 * 1000
const MAX_PROJECTS = 200

type Entry = {
  savedAt: number
  changePercent: number
  /** [label, day as epoch ms, total] per point. */
  points: Array<[string, number, number]>
}

let entries: Record<string, Entry> | null = null
/** Same entry, same object: the chart treats a new array as new data. */
const lines = new WeakMap<Entry, ProjectRequestsChartOverview>()

function isEntry(value: unknown): value is Entry {
  if (!value || typeof value !== 'object') return false
  const entry = value as Partial<Entry>
  return (
    typeof entry.savedAt === 'number' &&
    typeof entry.changePercent === 'number' &&
    Array.isArray(entry.points) &&
    entry.points.every(
      (point) =>
        Array.isArray(point) &&
        typeof point[0] === 'string' &&
        typeof point[1] === 'number' &&
        typeof point[2] === 'number',
    )
  )
}

function load(): Record<string, Entry> {
  if (entries) return entries
  entries = {}
  if (typeof window === 'undefined') return entries
  try {
    const raw = window.localStorage.getItem(PROJECT_LIST_REQUESTS_STORAGE_KEY)
    const parsed: unknown = raw ? JSON.parse(raw) : null
    if (parsed && typeof parsed === 'object') {
      for (const [projectId, entry] of Object.entries(parsed)) {
        if (isEntry(entry)) entries[projectId] = entry
      }
    }
  } catch {
    // Unreadable storage: start empty.
  }
  return entries
}

/** The line this browser last showed for the project, if it is recent. */
export function readProjectListRequests(
  projectId: string,
): ProjectRequestsChartOverview | undefined {
  const entry = load()[projectId]
  if (!entry || Date.now() - entry.savedAt > MAX_AGE_MS) return undefined
  let line = lines.get(entry)
  if (!line) {
    line = {
      changePercent: entry.changePercent,
      chartPoints: entry.points.map(([date, day, total]) => ({
        date,
        day: new Date(day),
        total,
      })),
    }
    lines.set(entry, line)
  }
  return line
}

/**
 * Remember fresh lines for the next load. `savedAt` is the query's
 * `dataUpdatedAt`, so data already stored is not written again.
 */
export function writeProjectListRequests(
  fresh: Array<{
    projectId: string
    data: ProjectRequestsChartOverview
    savedAt: number
  }>,
): void {
  if (typeof window === 'undefined') return
  const current = load()
  const changed = fresh.filter(
    ({ projectId, savedAt }) => (current[projectId]?.savedAt ?? 0) < savedAt,
  )
  if (changed.length === 0) return

  for (const { projectId, data, savedAt } of changed) {
    current[projectId] = {
      savedAt,
      changePercent: data.changePercent,
      points: data.chartPoints.map((point) => [
        point.date,
        point.day.getTime(),
        point.total,
      ]),
    }
  }

  const now = Date.now()
  entries = Object.fromEntries(
    Object.entries(current)
      .filter(([, entry]) => now - entry.savedAt <= MAX_AGE_MS)
      .sort(([, a], [, b]) => b.savedAt - a.savedAt)
      .slice(0, MAX_PROJECTS),
  )
  try {
    window.localStorage.setItem(
      PROJECT_LIST_REQUESTS_STORAGE_KEY,
      JSON.stringify(entries),
    )
  } catch {
    // Storage full or blocked: the cards still load, just without a head start.
  }
}

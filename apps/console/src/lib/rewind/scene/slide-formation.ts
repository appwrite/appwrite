import { buildCard, buildRing } from '../card'
import { addDays, dayOfYear, REWIND_YEAR, type RewindDates } from '../dates'
import { distanceBetween, getRegion } from '../places'
import { getNext, getPeak, PRODUCT_LABELS } from '../products'
import {
  getStepMilestones,
  MILESTONE_LABELS,
  formatShortDuration,
  countryName,
} from '../story'
import type {
  RewindChoices,
  RewindData,
  RewindDay,
  RewindGoalId,
  RewindMilestoneKind,
  RewindProductId,
  RewindSlideId,
} from '../types'
import type { Formation, FormationOptions } from './formation'
import {
  countryPoint,
  calendarFormation,
  cardRingFormation,
  columnsFormation,
  crowdFormation,
  deviceFormation,
  globeFormation,
  kitFormation,
  questFormation,
  ringFormation,
  yearFormation,
} from './formations'
import { highwayFormation } from './highway'
import { REACHED, reachFormation } from './reach'
import { releasesSince, roadFormation } from './road'
import { isStopBelow, routeFormation } from './route'
import type { TileIcon } from './tile-icons'

/** Text pinned to a point of the formation. */
export interface SlideLabel {
  id: string
  anchor: string
  title: string
  detail?: string
  /** Which side of the point the text sits on. */
  side: 'top' | 'bottom' | 'left' | 'right' | 'center'
  /** A chip keeps text readable on top of the scene. */
  look?: 'stat' | 'axis' | 'hot' | 'chip' | 'sign'
  /** A percentage that counts up as it comes in. */
  percent?: number
  /** Left out on phones, where there is no room for it. */
  wideOnly?: boolean
}

export interface SlideScene {
  /** Changes whenever the pieces have to move. */
  signature: string
  build: (options: FormationOptions) => Formation
  labels: (phone: boolean) => SlideLabel[]
}

interface SceneContext {
  data: RewindData
  choices: RewindChoices
  t: (text: string) => string
  dates: RewindDates
  language: string
  letterFont: string
}

const MILESTONE_ICONS: Record<RewindMilestoneKind, TileIcon> = {
  created: 'logo',
  web: 'app',
  mobile: 'phone',
  table: 'table',
  key: 'key',
  user: 'user',
  bucket: 'bucket',
  function: 'function',
  deploy: 'deploy',
}

const GOAL_ICONS: Record<RewindGoalId, TileIcon> = {
  launch: 'deploy',
  users: 'user',
  auth: 'lock',
  agent: 'agent',
}

const PRODUCT_ICONS: Record<RewindProductId, TileIcon> = {
  auth: 'user',
  databases: 'table',
  storage: 'bucket',
  functions: 'function',
  sites: 'app',
  messaging: 'message',
  realtime: 'realtime',
}

const none = () => []

/** A year of days would be hairlines on a phone, so it shows the weeks around the peak. */
function aroundPeak(days: RewindDay[], peak: Date | undefined): RewindDay[] {
  const SHOWN = 56
  if (days.length <= SHOWN) return days
  const best = days.findIndex((day) => day.date === peak)
  const from = Math.min(
    days.length - SHOWN,
    Math.max(0, best - Math.round(SHOWN * 0.62)),
  )
  return days.slice(from, from + SHOWN)
}

function arrivalScene({ data, t, dates }: SceneContext): SlideScene {
  const ring = buildRing(data)
  const user = data.project?.milestones.find((entry) => entry.kind === 'user')
  const inYear = (date: Date | null | undefined): date is Date =>
    date?.getFullYear() === REWIND_YEAR
  const moments = [
    { id: 'joined', at: data.joined, title: t('Joined Appwrite') },
    ...(inYear(data.agent?.at)
      ? [
          {
            id: 'agent',
            at: data.agent!.at,
            title: t('Connected an AI agent'),
          },
        ]
      : []),
    ...(inYear(user?.at)
      ? [{ id: 'user', at: user.at, title: t(MILESTONE_LABELS.user) }]
      : []),
    ...(data.project && inYear(data.project.createdAt)
      ? [
          {
            id: 'project',
            at: data.project.createdAt,
            title: t(MILESTONE_LABELS.created),
          },
        ]
      : []),
  ].map((moment) => ({ ...moment, day: dayOfYear(moment.at) }))
  // Labels closer than a month would sit on top of each other.
  const spread = moments.filter(
    (moment, index) =>
      !moments
        .slice(0, index)
        .some((other) => Math.abs(other.day - moment.day) < 30),
  )
  return {
    signature: JSON.stringify(ring),
    build: (options) =>
      ringFormation(
        ring,
        Object.fromEntries(spread.map((moment) => [moment.id, moment.day])),
        options,
      ),
    labels: () => [
      ...spread.map((moment) => ({
        id: moment.id,
        anchor: moment.id,
        title: dates.day(moment.at),
        detail: moment.title,
        side: moment.day > 182 ? ('left' as const) : ('right' as const),
        wideOnly: true,
      })),
    ],
  }
}

export function getSlideScene(
  id: RewindSlideId,
  context: SceneContext,
): SlideScene {
  const { data, choices, t, dates, language } = context
  const { project } = data
  switch (id) {
    case 'opening':
      return {
        signature: context.letterFont,
        build: (options) => yearFormation(context.letterFont, options),
        labels: none,
      }
    case 'arrival':
      return arrivalScene(context)
    case 'tenure':
      return {
        signature: data.joined.toDateString(),
        build: (options) => roadFormation(data.joined, data.today, options),
        labels: (phone) => [
          {
            id: 'joined',
            anchor: 'joined',
            title: dates.month(data.joined),
            side: phone ? 'top' : 'left',
          },
          ...releasesSince(data.joined, data.today).map((release) => ({
            id: release.name,
            anchor: release.name,
            title: release.name,
            detail: dates.shortMonth(release.at, true),
            side: 'top' as const,
            look: 'sign' as const,
          })),
        ],
      }
    case 'steps': {
      const steps = project ? getStepMilestones(project) : []
      return {
        signature: steps
          .map((step) => `${step.kind} ${step.at.getTime()}`)
          .join(),
        build: (options) =>
          routeFormation(
            steps.map((step) => ({ id: step.kind, at: step.at })),
            options,
          ),
        labels: (phone) =>
          steps.map((step, index) => ({
            id: step.kind,
            anchor: step.kind,
            title: t(MILESTONE_LABELS[step.kind]),
            detail:
              index === 0
                ? dates.day(step.at)
                : formatShortDuration(
                    step.at.getTime() - steps[0].at.getTime(),
                    t,
                  ),
            side: phone
              ? ('right' as const)
              : isStopBelow(index, steps.length)
                ? ('bottom' as const)
                : ('top' as const),
          })),
      }
    }
    case 'products': {
      const rows = (project?.split ?? []).slice(0, 4)
      if (rows.length) {
        return {
          signature: JSON.stringify(rows),
          build: (options) => highwayFormation(rows, options),
          labels: () =>
            rows.map((row) => ({
              id: row.id,
              anchor: row.id,
              title: `${row.percent}%`,
              percent: row.percent,
              detail: t(PRODUCT_LABELS[row.id]),
              side: 'top',
              look: 'stat',
            })),
        }
      }
      const products = project?.products ?? []
      return {
        signature: products.join(),
        build: (options) =>
          kitFormation(
            products.map((product) => ({
              id: product,
              icon: PRODUCT_ICONS[product],
            })),
            options,
          ),
        labels: () =>
          products.map((product) => ({
            id: product,
            anchor: product,
            title: t(PRODUCT_LABELS[product]),
            side: 'bottom',
          })),
      }
    }
    case 'agents': {
      const { agent } = data
      const at = agent?.at ?? data.today
      const from = agent?.createdAt ?? at
      const day = (date: Date) =>
        date.getFullYear() === REWIND_YEAR
          ? dates.short(date)
          : dates.full(date)
      return {
        signature: 'reach',
        build: reachFormation,
        labels: (phone) => [
          {
            id: 'project',
            anchor: 'project',
            title: agent?.project ?? '',
            detail: day(from),
            side: phone ? 'right' : 'top',
          },
          {
            id: 'agent',
            anchor: 'agent',
            title: t('AI agent'),
            detail: day(at),
            side: phone ? 'right' : 'top',
          },
          ...REACHED.map(({ id: product }) => ({
            id: product,
            anchor: product,
            title: t(PRODUCT_LABELS[product]),
            side: phone ? ('bottom' as const) : ('right' as const),
          })),
        ],
      }
    }
    case 'days': {
      const all = project?.days ?? []
      const peak = project && getPeak(project)
      return {
        signature: all.map((day) => day.total).join(),
        build: (options) =>
          columnsFormation(
            options.phone ? aroundPeak(all, peak?.date) : all,
            options,
          ),
        labels: (phone) => {
          const days = phone ? aroundPeak(all, peak?.date) : all
          const best = days.findIndex((day) => day.date === peak?.date)
          const last = days.length - 1
          const isMonth = last < 31
          const step = isMonth ? (phone ? last / 2 : 7) : 1
          const marks = days
            .map((_, index) => index)
            .filter((index) =>
              isMonth
                ? index % step < 1
                : days[index].date.getDate() === 1 &&
                  (!phone ||
                    last < 130 ||
                    days[index].date.getMonth() % 3 === 0),
            )
            .filter(
              (index) => Math.abs(index - best) > last * (phone ? 0.17 : 0.07),
            )
          return [
            ...marks.map((index) => ({
              id: `day-${index}`,
              anchor: `day-${index}`,
              title: isMonth
                ? dates.short(days[index].date)
                : dates.shortMonth(days[index].date, false),
              side: 'bottom' as const,
              look: 'axis' as const,
            })),
            {
              id: 'best-date',
              anchor: `day-${best}`,
              title: peak ? dates.short(peak.date) : '',
              side: 'bottom' as const,
              look: 'hot' as const,
            },
          ]
        },
      }
    }
    case 'ships': {
      const { days, isRecent } = data.ships
      const range = isRecent
        ? { from: addDays(data.today, -89), to: data.today }
        : {
            from: new Date(REWIND_YEAR, 0, 1),
            to: new Date(REWIND_YEAR, 11, 31),
          }
      const first = range.from.getMonth()
      const count = range.to.getMonth() - first + 1
      return {
        signature: JSON.stringify([days, isRecent]),
        build: (options) =>
          calendarFormation(days, { ...range, today: data.today }, options),
        labels: () =>
          Array.from({ length: count }, (_, index) => ({
            id: `month-${first + index}`,
            anchor: `month-${first + index}`,
            title: dates.shortMonth(
              new Date(REWIND_YEAR, first + index, 1),
              false,
            ),
            side: 'bottom',
            look: 'axis',
          })),
      }
    }
    case 'next': {
      const next = project && getNext(project)
      if (next?.kind === 'users') {
        return {
          signature: `${next.goal} ${next.progress}`,
          build: (options) => crowdFormation(next.goal, next.progress, options),
          labels: none,
        }
      }
      const untried = next?.product ?? 'auth'
      // The row stays readable with the ghost in it.
      const tried = (project?.products ?? []).slice(-4)
      return {
        signature: `${tried.join()} ${untried}`,
        build: (options) =>
          kitFormation(
            [
              ...tried.map((product) => ({
                id: product,
                icon: PRODUCT_ICONS[product],
              })),
              { id: 'next', icon: PRODUCT_ICONS[untried], isGhost: true },
            ],
            options,
          ),
        labels: () => [
          ...tried.map((product) => ({
            id: product,
            anchor: product,
            title: t(PRODUCT_LABELS[product]),
            side: 'bottom' as const,
            look: 'axis' as const,
          })),
          {
            id: 'next',
            anchor: 'next',
            title: t(PRODUCT_LABELS[untried]),
            side: 'bottom',
            look: 'hot',
          },
        ],
      }
    }
    case 'quest': {
      const first = project?.milestones[1]?.kind ?? 'created'
      return {
        signature: choices.goal ?? first,
        build: (options) =>
          questFormation(
            choices.goal ? GOAL_ICONS[choices.goal] : MILESTONE_ICONS[first],
            choices.goal !== null,
            options,
          ),
        labels: none,
      }
    }
    case 'world': {
      const countries = project?.countries ?? []
      const region = getRegion(project?.region)
      const { home } = data
      const isWorld = countries.length > 1
      // Neighbors share a spot on the globe, so only the bigger one is named.
      const named = countries.reduce<{ id: string; percent: number }[]>(
        (kept, share) =>
          share.percent > 0 &&
          kept.length < 4 &&
          kept.every(
            ({ id }) =>
              distanceBetween(countryPoint(id), countryPoint(share.id)) > 1800,
          )
            ? [...kept, share]
            : kept,
        [],
      )
      return {
        signature: JSON.stringify([countries, home, project?.region]),
        build: (options) =>
          globeFormation(
            { countries, home, region: region?.at ?? null },
            options,
          ),
        labels: (phone) => [
          ...(region && !phone
            ? [
                {
                  id: 'hub',
                  anchor: 'hub',
                  title: t(region.city),
                  side: 'bottom' as const,
                  look: 'chip' as const,
                },
              ]
            : []),
          ...(isWorld
            ? named.slice(0, phone ? 1 : 4).map((share) => ({
                id: share.id,
                anchor: share.id,
                title: `${countryName(share.id, language)} ${share.percent}%`,
                side: 'top' as const,
                look: 'chip' as const,
              }))
            : home && region && !phone
              ? [
                  {
                    id: 'home',
                    anchor: 'home',
                    title: countryName(home.country, language),
                    side: 'top' as const,
                    look: 'chip' as const,
                  },
                ]
              : []),
        ],
      }
    }
    case 'blueprint':
      return {
        signature: choices.app,
        build: (options) => deviceFormation(choices.app, options),
        labels: none,
      }
    case 'start':
    case 'card': {
      const ring = buildRing(data, choices.show.numbers)
      const { tone } = buildCard({ data, choices, t, language })
      return {
        signature: `${tone}${JSON.stringify(ring)}`,
        build: () =>
          cardRingFormation(ring, tone, id === 'card' || project !== null),
        labels: none,
      }
    }
  }
}

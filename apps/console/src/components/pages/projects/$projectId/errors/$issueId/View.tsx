import { useState, type ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { ArrowRight } from 'lucide-react'
import {
  issueEventQueryOptions,
  issueEventsQueryOptions,
  issueQueryOptions,
  issueTagsQueryOptions,
  useEscalationMembers,
  useProject,
} from '@/lib/react-query/hooks'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { useT } from '@/lib/i18n/translate'
import {
  OverviewStatTiles,
  type OverviewStatTile,
} from '../../shared/OverviewStatTiles'
import { SettingsCard } from '../../monitors/$monitorId/settings/Card'
import { EventsChart } from '../_components/EventsChart'
import { EventDetails } from '../_components/EventDetails'
import { EventDrawer } from '../_components/EventDrawer'
import { IssueStatusBadge, LevelBadge } from '../_components/IssueBadges'

const RECENT_EVENTS = 5

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 px-6 py-3">
      <span className="shrink-0 text-[13px] text-muted-foreground">
        {label}
      </span>
      <div className="min-w-0 text-end text-[13px] text-foreground break-words">
        {children}
      </div>
    </div>
  )
}

/** What the issue is, how often it happens, and its latest event in full. */
export function View({
  projectId,
  issueId,
}: {
  projectId: string
  issueId: string
}) {
  const t = useT()
  const { data: issue } = useQuery(issueQueryOptions(projectId, issueId))
  const { data: events } = useQuery(issueEventsQueryOptions(projectId, issueId))
  const { data: tags } = useQuery(issueTagsQueryOptions(projectId, issueId))
  const latest = events?.events[0]
  // The list may trim a payload; the latest event is read in full.
  const { data: latestFull } = useQuery(
    issueEventQueryOptions(projectId, issueId, latest?.$id),
  )
  const { project } = useProject(projectId)
  const { memberName } = useEscalationMembers(project?.teamId)
  const [selected, setSelected] = useState<Models.ErrorEvent | null>(null)

  if (!issue) return null

  const items: OverviewStatTile[] = [
    { label: t('Events'), value: issue.count.toLocaleString() },
    { label: t('Users affected'), value: issue.userCount.toLocaleString() },
    {
      label: t('First seen'),
      value: (
        <DateTooltip
          date={issue.firstSeen}
          className="text-[20px] font-semibold text-foreground"
        />
      ),
    },
    {
      label: t('Last seen'),
      value: (
        <DateTooltip
          date={issue.lastSeen}
          live
          className="text-[20px] font-semibold text-foreground"
        />
      ),
    },
  ]

  return (
    <div className="w-full min-w-0 space-y-6 overflow-x-hidden">
      <OverviewStatTiles items={items} />

      <EventsChart projectId={projectId} issueId={issueId} />

      <div className="flex flex-col gap-6 lg:flex-row lg:items-start">
        <div className="flex min-w-0 flex-1 flex-col gap-6">
          <SettingsCard
            title={t('Latest event')}
            description={
              latest ? (
                <DateTooltip date={latest.time} className="text-[13px]" />
              ) : undefined
            }
          >
            {latest ? (
              <EventDetails event={latestFull ?? latest} />
            ) : (
              <p className="text-[13px] text-muted-foreground">
                {t('No events recorded yet.')}
              </p>
            )}
          </SettingsCard>

          <SettingsCard title={t('Recent events')} flush>
            {events && events.events.length > 0 ? (
              <ul className="divide-y divide-border">
                {events.events.slice(0, RECENT_EVENTS).map((event) => (
                  <li key={event.$id}>
                    <button
                      type="button"
                      className="flex w-full flex-col gap-1 px-6 py-3 text-start transition-colors hover:bg-muted/30"
                      onClick={() => setSelected(event)}
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <LevelBadge level={event.level} />
                        <DateTooltip
                          date={event.time}
                          className="text-[12px] text-muted-foreground"
                        />
                        {event.environment ? (
                          <span className="font-mono text-[12px] text-muted-foreground">
                            {event.environment}
                          </span>
                        ) : null}
                      </div>
                      <p className="line-clamp-2 font-mono text-[12px] text-foreground">
                        {event.message || event.type || event.$id}
                      </p>
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="px-6 py-4 text-[13px] text-muted-foreground">
                {t('No events recorded yet.')}
              </p>
            )}
            <div className="border-t border-border px-6 py-3">
              <Link
                to="/projects/$projectId/errors/$issueId/events"
                params={{ projectId, issueId }}
                className="inline-flex items-center gap-1.5 text-[13px] font-medium text-muted-foreground hover:text-foreground"
              >
                {t('View all events')}
                <ArrowRight className="h-3.5 w-3.5" />
              </Link>
            </div>
          </SettingsCard>
        </div>

        <aside className="flex w-full shrink-0 flex-col gap-6 lg:w-[320px]">
          <SettingsCard title={t('Details')} flush>
            <div className="divide-y divide-border">
              <Row label={t('Status')}>
                <IssueStatusBadge
                  status={issue.status}
                  substatus={issue.substatus}
                />
              </Row>
              <Row label={t('Level')}>
                <LevelBadge level={issue.level} />
              </Row>
              {issue.resolvedInRelease ? (
                <Row label={t('Resolved in release')}>
                  <span className="font-mono">{issue.resolvedInRelease}</span>
                </Row>
              ) : null}
              {issue.ignoreUntil ? (
                <Row label={t('Ignored until')}>
                  <DateTooltip date={issue.ignoreUntil} />
                </Row>
              ) : null}
              {issue.ignoreCount ? (
                <Row label={t('Reopens at')}>
                  {`${issue.ignoreCount.toLocaleString()} ${t('events')}`}
                </Row>
              ) : null}
              {issue.assigneeId ? (
                <Row label={t('Assignee')}>{memberName(issue.assigneeId)}</Row>
              ) : null}
              {issue.platform ? (
                <Row label={t('Platform')}>{issue.platform}</Row>
              ) : null}
              {issue.culprit ? (
                <Row label={t('Culprit')}>
                  <span className="font-mono">{issue.culprit}</span>
                </Row>
              ) : null}
              {issue.firstRelease ? (
                <Row label={t('First release')}>
                  <span className="font-mono">{issue.firstRelease}</span>
                </Row>
              ) : null}
              {issue.lastRelease ? (
                <Row label={t('Last release')}>
                  <span className="font-mono">{issue.lastRelease}</span>
                </Row>
              ) : null}
              {issue.environments.length > 0 ? (
                <Row label={t('Environments')}>
                  {issue.environments.join(', ')}
                </Row>
              ) : null}
              {issue.resourceId ? (
                <Row
                  label={
                    issue.resourceType === 'site' ? t('Site') : t('Function')
                  }
                >
                  <span className="font-mono">{issue.resourceId}</span>
                </Row>
              ) : null}
            </div>
          </SettingsCard>

          <SettingsCard title={t('Tags')} flush>
            {tags && tags.tags.length > 0 ? (
              <div className="divide-y divide-border">
                {tags.tags.map((tag) => (
                  <Row key={tag.key} label={tag.key}>
                    <span className="tabular-nums text-muted-foreground">
                      {tag.total.toLocaleString()}
                    </span>
                  </Row>
                ))}
              </div>
            ) : (
              <p className="px-6 py-4 text-[13px] text-muted-foreground">
                {t('No tags yet')}
              </p>
            )}
            <div className="border-t border-border px-6 py-3">
              <Link
                to="/projects/$projectId/errors/$issueId/tags"
                params={{ projectId, issueId }}
                className="inline-flex items-center gap-1.5 text-[13px] font-medium text-muted-foreground hover:text-foreground"
              >
                {t('View tag values')}
                <ArrowRight className="h-3.5 w-3.5" />
              </Link>
            </div>
          </SettingsCard>
        </aside>
      </div>

      <EventDrawer
        projectId={projectId}
        issueId={issueId}
        event={selected}
        onOpenChange={(open) => {
          if (!open) setSelected(null)
        }}
      />
    </div>
  )
}

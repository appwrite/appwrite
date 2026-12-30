import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Tags } from 'lucide-react'
import {
  issueQueryOptions,
  issueTagQueryOptions,
  issueTagsQueryOptions,
} from '@/lib/react-query/hooks'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { useT } from '@/lib/i18n/translate'
import { SettingsCard } from '../../../monitors/$monitorId/settings/Card'
import { BreakdownRow } from '../../../analytics/_components/BreakdownRow'

const percent = (part: number, whole: number) =>
  whole > 0 ? Math.round((part / whole) * 100) : 0

/** The tags the issue's events carry, and how one tag's values are spread. */
export function View({
  projectId,
  issueId,
}: {
  projectId: string
  issueId: string
}) {
  const t = useT()
  const { data: issue } = useQuery(issueQueryOptions(projectId, issueId))
  const { data: tags, isLoading } = useQuery(
    issueTagsQueryOptions(projectId, issueId),
  )
  const [picked, setPicked] = useState<string | null>(null)
  const key = picked ?? tags?.tags[0]?.key ?? null
  const { data: values } = useQuery(
    issueTagQueryOptions(projectId, issueId, key),
  )

  if (isLoading && !tags) return null

  if (!tags || tags.tags.length === 0) {
    return (
      <EmptyState
        icon={Tags}
        title={t('No tags yet')}
        description={t('Tags your apps send with events will appear here.')}
        variant="card"
      />
    )
  }

  const events = issue?.count ?? 0
  const top = values?.values[0]?.count ?? 0
  const valuesTotal =
    values?.values.reduce((sum, value) => sum + value.count, 0) ?? 0

  return (
    <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
      <SettingsCard
        title={t('Tags')}
        description={t('Share of the issue events that carry each tag.')}
      >
        <div className="flex flex-col gap-1">
          {tags.tags.map((tag) => (
            <BreakdownRow
              key={tag.key}
              label={tag.key}
              value={tag.total}
              share={percent(tag.total, events)}
              barPercent={percent(tag.total, events)}
              mono
              active={tag.key === key}
              onClick={() => setPicked(tag.key)}
            />
          ))}
        </div>
      </SettingsCard>

      <SettingsCard
        title={key ?? t('Values')}
        description={t(
          'How the values of this tag are spread over the events.',
        )}
      >
        {values && values.values.length > 0 ? (
          <div className="flex flex-col gap-1">
            {values.values.map((value) => (
              <BreakdownRow
                key={value.value}
                label={value.value}
                value={value.count}
                share={percent(value.count, valuesTotal)}
                barPercent={percent(value.count, top)}
                mono
              />
            ))}
          </div>
        ) : (
          <p className="text-[13px] text-muted-foreground">
            {t('No values recorded for this tag.')}
          </p>
        )}
      </SettingsCard>
    </div>
  )
}

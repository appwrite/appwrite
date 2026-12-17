import { useEffect, useMemo, useState } from 'react'
import { Label } from '@/components/ui/label'
import { cn } from '@/lib/utils'
import { SpecificationSliders } from '@/components/global/shared/SpecificationSliders'
import { SpecificationsUpgradeNote } from '@/components/global/shared/SpecificationsUpgradeNote'
import { useFunctionSpecifications } from '@/lib/react-query/hooks'
import {
  formatSpecificationLabel,
  getFirstEnabledSpecification,
  hasUnavailableSpecifications,
  SpecificationType,
} from '@/lib/specifications'
import { useT } from '@/lib/i18n/translate'
import type { AnalyticsActionId } from '@/lib/analytics-actions'

type Props = {
  projectId?: string
  orgId?: string
  analytics: AnalyticsActionId
  buildSpecification: string
  runtimeSpecification: string
  onBuildSpecificationChange: (slug: string) => void
  onRuntimeSpecificationChange: (slug: string) => void
}

type Phase = 'build' | 'runtime'

/**
 * Builds and executions have separate specifications, each from its own list.
 * The tabs show both choices; the sliders edit the selected one.
 */
export function SpecificationFields({
  projectId,
  orgId,
  analytics,
  buildSpecification,
  runtimeSpecification,
  onBuildSpecificationChange,
  onRuntimeSpecificationChange,
}: Props) {
  const t = useT()
  const [phase, setPhase] = useState<Phase>('build')
  const { data: buildData } = useFunctionSpecifications(
    projectId,
    SpecificationType.Builds,
  )
  const { data: runtimeData } = useFunctionSpecifications(
    projectId,
    SpecificationType.Runtimes,
  )
  const builds = useMemo(() => buildData?.specifications ?? [], [buildData])
  const runtimes = useMemo(
    () => runtimeData?.specifications ?? [],
    [runtimeData],
  )

  useEffect(() => {
    if (builds.length > 0 && !buildSpecification) {
      const first = getFirstEnabledSpecification(builds)
      if (first?.slug) onBuildSpecificationChange(first.slug)
    }
  }, [builds, buildSpecification, onBuildSpecificationChange])

  useEffect(() => {
    if (runtimes.length > 0 && !runtimeSpecification) {
      const first = getFirstEnabledSpecification(runtimes)
      if (first?.slug) onRuntimeSpecificationChange(first.slug)
    }
  }, [runtimes, runtimeSpecification, onRuntimeSpecificationChange])

  if (builds.length === 0 && runtimes.length === 0) return null

  const phases = [
    {
      key: 'build' as const,
      title: t('Build'),
      name: t('Build specification'),
      help: t('CPU and memory for building each deployment.'),
      specifications: builds,
      value: buildSpecification,
      onChange: onBuildSpecificationChange,
    },
    {
      key: 'runtime' as const,
      title: t('Runtime'),
      name: t('Runtime specification'),
      help: t('CPU and memory for each execution.'),
      specifications: runtimes,
      value: runtimeSpecification,
      onChange: onRuntimeSpecificationChange,
    },
  ].filter((p) => p.specifications.length > 0)
  const active = phases.find((p) => p.key === phase) ?? phases[0]

  return (
    <div className="space-y-2">
      <Label className="text-[13px]">{t('Specifications')}</Label>
      <div
        role="tablist"
        aria-label={t('Specifications')}
        className={cn(
          'grid gap-1 rounded-lg border border-border bg-muted/30 p-1',
          phases.length > 1 ? 'grid-cols-2' : 'grid-cols-1',
        )}
      >
        {phases.map((p) => {
          const selected = p.key === active.key
          const spec = p.specifications.find((s) => s.slug === p.value)
          return (
            <button
              key={p.key}
              type="button"
              role="tab"
              id={`specification-tab-${p.key}`}
              aria-selected={selected}
              aria-controls={`specification-panel-${p.key}`}
              onClick={() => setPhase(p.key)}
              className={cn(
                'flex flex-col items-start gap-0.5 rounded-md border px-3 py-2 text-start transition-colors',
                selected
                  ? 'border-border bg-card shadow-xs'
                  : 'border-transparent hover:bg-muted/50',
              )}
            >
              <span className="text-[13px] font-medium text-foreground">
                {p.title}
              </span>
              <span className="text-[12px] tabular-nums text-muted-foreground">
                {formatSpecificationLabel(spec) ?? '—'}
              </span>
            </button>
          )
        })}
      </div>
      <div
        role="tabpanel"
        id={`specification-panel-${active.key}`}
        aria-labelledby={`specification-tab-${active.key}`}
        className="space-y-3 rounded-lg border border-border px-4 py-4"
      >
        <SpecificationSliders
          name={active.name}
          specifications={active.specifications}
          value={active.value}
          onChange={active.onChange}
        />
        <p className="text-[11px] text-muted-foreground">{active.help}</p>
      </div>
      {(hasUnavailableSpecifications(builds) ||
        hasUnavailableSpecifications(runtimes)) && (
        <SpecificationsUpgradeNote orgId={orgId} analytics={analytics} />
      )}
    </div>
  )
}

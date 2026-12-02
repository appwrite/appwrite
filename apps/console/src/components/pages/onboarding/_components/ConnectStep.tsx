import { useMemo, useState } from 'react'
import { Bot, CodeXml, type LucideIcon } from 'lucide-react'
import { getApiEndpoint } from '@/lib/appwrite/sdk'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import { useProject } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import {
  isOnboardingBuildPath,
  type OnboardingBuildPath,
} from '@/lib/onboarding/flow'
import type { OnboardingSimulation } from '@/lib/onboarding/simulation'
import { ONBOARDING_SIMULATED_EXISTING_PROJECTS } from '@/lib/onboarding/simulation'
import {
  AgentPath,
  SdkPath,
  type OnboardingConnectProject,
} from './ConnectSections'
import { OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

function PathCard({
  icon: Icon,
  title,
  description,
  selected,
  onSelect,
}: {
  icon: LucideIcon
  title: string
  description: string
  selected: boolean
  onSelect: () => void
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        'flex w-full cursor-pointer items-start gap-3 rounded-xl border px-4 py-3.5 text-start transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring/50',
        selected
          ? 'border-[color-mix(in_oklch,var(--brand-cta)_55%,transparent)] bg-[color-mix(in_oklch,var(--brand-cta)_6%,transparent)]'
          : 'border-border hover:bg-muted/40',
      )}
    >
      <Icon
        className={cn(
          'mt-0.5 h-[18px] w-[18px] shrink-0',
          selected ? 'text-[var(--brand-cta)]' : 'text-muted-foreground',
        )}
      />
      <span className="min-w-0 flex-1">
        <span className="block text-[14px] font-medium text-foreground">
          {title}
        </span>
        <span className="block truncate text-[12px] text-muted-foreground">
          {description}
        </span>
      </span>
    </button>
  )
}

/**
 * Step 5: connect the project to a coding agent (MCP, plugins, one setup
 * prompt) or to code (an SDK of their choice, endpoint, API key, CLI).
 */
export function ConnectStep({
  frame,
  prefs,
  update,
  track,
  simulation,
  onFinish,
}: OnboardingStepProps & {
  simulation: OnboardingSimulation | null
  onFinish: (path: OnboardingBuildPath | null) => void
}) {
  const t = useT()
  const [path, setPath] = useState<OnboardingBuildPath | null>(
    isOnboardingBuildPath(prefs.path) ? prefs.path : null,
  )

  const liveProjectId = simulation ? undefined : (prefs.projectId ?? undefined)
  const { project: liveProject } = useProject(liveProjectId)

  const project: OnboardingConnectProject = useMemo(() => {
    if (simulation) {
      const simulated = [
        ...simulation.createdProjects,
        ...ONBOARDING_SIMULATED_EXISTING_PROJECTS,
      ].find((item) => item.$id === prefs.projectId)
      return simulated
        ? {
            id: simulated.$id,
            name: simulated.name,
            endpoint: getApiEndpoint(simulated.region),
          }
        : null
    }
    if (!liveProject) return null
    return {
      id: liveProject.$id,
      name: liveProject.name,
      endpoint: getApiEndpoint(liveProject.region),
    }
  }, [liveProject, prefs.projectId, simulation])

  const choosePath = (next: OnboardingBuildPath) => {
    setPath(next)
    if (next !== prefs.path) {
      update({ path: next })
      track(ONBOARDING_EVENTS.pathSelected, { path: next })
    }
  }

  return (
    <OnboardingShell
      step="connect"
      title={t('Connect Appwrite to your agent')}
      description={
        project
          ? t(
              'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites in {project}.',
            ).replace('{project}', project.name)
          : t(
              'Give your coding agent or your app one connection to auth, databases, storage, functions, and sites.',
            )
      }
      badge="final"
      onBack={frame.onBack}
      notice={frame.notice}
      primary={{
        label: t('Get started'),
        onClick: () => onFinish(path),
        disabled: !path,
        disabledReason: t('Choose how you will build to continue'),
      }}
    >
      <div className="space-y-10">
        <section className="space-y-3">
          <h2 className="text-[17px] font-semibold tracking-tight text-foreground">
            {t('How will you build with Appwrite?')}
          </h2>
          <div
            role="radiogroup"
            aria-label={t('How will you build with Appwrite?')}
            className="grid grid-cols-1 gap-2 sm:grid-cols-2"
          >
            <PathCard
              icon={Bot}
              title={t('With an AI agent')}
              description={t('Claude Code, Codex, Cursor, and more')}
              selected={path === 'agent'}
              onSelect={() => choosePath('agent')}
            />
            <PathCard
              icon={CodeXml}
              title={t('With the SDKs and API')}
              description={t('Web, mobile, and server SDKs, or REST')}
              selected={path === 'sdk'}
              onSelect={() => choosePath('sdk')}
            />
          </div>
        </section>

        {path === 'agent' ? (
          <AgentPath
            project={project}
            building={prefs.building}
            track={track}
            simulatedConnected={
              simulation ? simulation.scenario.agentConnected : null
            }
          />
        ) : null}
        {path === 'sdk' ? (
          <SdkPath
            project={project}
            track={track}
            simulated={simulation !== null}
            initialSdk={prefs.sdk}
            onSdkChange={(sdk) => update({ sdk })}
          />
        ) : null}
      </div>
    </OnboardingShell>
  )
}

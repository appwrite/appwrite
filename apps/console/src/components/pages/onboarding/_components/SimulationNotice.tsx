import { useNavigate } from '@tanstack/react-router'
import { FlaskConical } from 'lucide-react'
import { cn } from '@/lib/utils'
import { ONBOARDING_PATH } from '@/lib/onboarding/flow'
import {
  startOnboardingSimulation,
  stopOnboardingSimulation,
  type OnboardingSimulation,
} from '@/lib/onboarding/simulation'

const LINK_CLASS =
  'cursor-pointer font-medium text-[var(--network-globe-edge)] underline-offset-2 hover:underline'

/**
 * Debug-only banner on `/onboarding` while Debug → Onboarding simulates a new
 * account. Developer tooling: English and LTR, never translated.
 */
export function SimulationNotice({
  simulation,
}: {
  simulation: OnboardingSimulation
}) {
  const navigate = useNavigate()
  const scenario = [
    simulation.scenario.hasProjects ? 'has projects' : 'no projects',
    simulation.scenario.agentConnected ? 'agent connected' : 'no agent',
  ].join(', ')

  return (
    <div
      dir="ltr"
      lang="en"
      className={cn(
        'mb-6 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-lg border border-dashed px-3 py-2 text-[12px]',
        'border-[color-mix(in_srgb,var(--network-globe-edge)_45%,var(--border))] text-[var(--network-globe-edge)]/80',
      )}
      data-analytics-track="false"
    >
      <FlaskConical className="h-3.5 w-3.5 shrink-0" />
      <span className="min-w-0 flex-1">
        Simulating a new account ({scenario}). Nothing is saved to your account
        and no project or key is created.
      </span>
      <button
        type="button"
        className={LINK_CLASS}
        onClick={() => {
          startOnboardingSimulation()
          navigate({ to: ONBOARDING_PATH, search: { step: 'community' } })
        }}
      >
        Restart
      </button>
      <button
        type="button"
        className={LINK_CLASS}
        onClick={() => {
          // Leave first: stopping while mounted would flip the page to the
          // real account for a render.
          void navigate({ to: '/console' }).then(() => stopOnboardingSimulation())
        }}
      >
        Stop
      </button>
    </div>
  )
}

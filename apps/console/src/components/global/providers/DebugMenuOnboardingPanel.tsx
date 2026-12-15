import { useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  changeAccountPrefs,
  syncConsoleAccountAfterMutation,
  type ConsoleAccountCache,
} from '@/lib/react-query/hooks/auth'
import { saveOnboardingPrefs } from '@/lib/react-query/hooks/onboarding-flow'
import {
  parseOnboardingPrefs,
  removeOnboardingPrefsFromPrefs,
  type UserPrefs,
  type OnboardingPrefs,
} from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'
import {
  getOnboardingStepIndex,
  isOnboardingStepId,
  shouldOpenOnboarding,
  startOnboardingPrefs,
  ONBOARDING_PATH,
  ONBOARDING_STEPS,
  type OnboardingStepId,
} from '@/lib/onboarding/flow'
import {
  DEFAULT_ONBOARDING_SIMULATION_SCENARIO,
  setOnboardingSimulationScenario,
  startOnboardingSimulation,
  stopOnboardingSimulation,
  updateOnboardingSimulation,
  useOnboardingSimulation,
  type OnboardingSimulationScenario,
} from '@/lib/onboarding/simulation'
import {
  isOnboardingVariant,
  setOnboardingVariant,
  useOnboardingVariant,
  type OnboardingVariant,
} from '@/lib/onboarding/variant'

const STEP_LABELS: Record<OnboardingStepId, string> = {
  community: 'Community',
  source: 'Source',
  role: 'Role',
  project: 'Project',
  connect: 'Connect',
}

const MUTED = 'text-[11px] leading-relaxed text-[var(--network-globe-edge)]/80'

const VARIANT_OPTIONS: {
  id: OnboardingVariant
  label: string
  description: string
}[] = [
  {
    id: 'current',
    label: 'Classic',
    description:
      'New accounts land on the organization overview, with the Get started checklist in each project.',
  },
  {
    id: 'signup',
    label: 'Sign-up flow',
    description:
      'New accounts (under 3 days old) go through /onboarding first: community and credits, source, role, first project, and connect.',
  },
]

function formatDate(value: string): string {
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString()
}

function describeProgress(prefs: OnboardingPrefs): string {
  if (prefs.completedAt) return `Completed ${formatDate(prefs.completedAt)}`
  if (prefs.dismissedAt) return `Left early ${formatDate(prefs.dismissedAt)}`
  if (!prefs.startedAt) return 'Not started'
  const step = isOnboardingStepId(prefs.step) ? prefs.step : ONBOARDING_STEPS[0]
  return `In progress: step ${getOnboardingStepIndex(step) + 1} of ${ONBOARDING_STEPS.length} (${STEP_LABELS[step]})`
}

function describeAnswers(prefs: OnboardingPrefs): string | null {
  const parts = [
    prefs.community.length ? `community: ${prefs.community.join(', ')}` : null,
    prefs.source
      ? `source: ${prefs.source}${prefs.sourceDetail ? ' (+ text)' : ''}`
      : null,
    prefs.role ? `role: ${prefs.role}` : null,
    prefs.building.length ? `building: ${prefs.building.join(', ')}` : null,
    prefs.projectId ? `project: ${prefs.projectId}` : null,
    prefs.path ? `path: ${prefs.path}` : null,
  ].filter(Boolean)
  return parts.length ? parts.join(' · ') : null
}

function ToggleRow({
  id,
  label,
  description,
  checked,
  onCheckedChange,
}: {
  id: string
  label: string
  description: string
  checked: boolean
  onCheckedChange: (checked: boolean) => void
}) {
  return (
    <div className="flex items-start justify-between gap-3">
      <div className="min-w-0">
        <Label htmlFor={id} className="text-[12px] font-medium text-foreground">
          {label}
        </Label>
        <p className={MUTED}>{description}</p>
      </div>
      <Switch id={id} checked={checked} onCheckedChange={onCheckedChange} />
    </div>
  )
}

/**
 * Debug → Onboarding: pick which onboarding new accounts get in this browser,
 * and walk the sign-up flow without signing up. Simulation keeps everything
 * in this browser; replay runs the real flow on the signed-in account.
 * Developer tooling: English and LTR.
 */
export function DebugMenuOnboardingPanel({
  onLaunch,
}: {
  onLaunch?: () => void
}) {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { account } = useAuth()
  const { isCloud } = useConsoleProfile()
  const variant = useOnboardingVariant()
  const simulation = useOnboardingSimulation()
  const [draftScenario, setDraftScenario] =
    useState<OnboardingSimulationScenario>(
      DEFAULT_ONBOARDING_SIMULATION_SCENARIO,
    )
  const [busy, setBusy] = useState(false)

  const scenario = simulation?.scenario ?? draftScenario
  const setScenario = (patch: Partial<OnboardingSimulationScenario>) => {
    if (simulation) setOnboardingSimulationScenario(patch)
    else setDraftScenario((current) => ({ ...current, ...patch }))
  }

  const accountCache = account as
    | (ConsoleAccountCache & { $createdAt?: string })
    | undefined
  const accountPrefs = parseOnboardingPrefs(
    accountCache?.prefs as UserPrefs | undefined,
  )
  const due =
    !!accountCache?.$createdAt &&
    shouldOpenOnboarding(
      accountCache as Parameters<typeof shouldOpenOnboarding>[0],
      variant,
    )

  const openStep = (step: OnboardingStepId) => {
    navigate({ to: ONBOARDING_PATH, search: { step } })
    onLaunch?.()
  }

  const simulateFrom = (step: OnboardingStepId) => {
    if (simulation) {
      updateOnboardingSimulation((current) => ({
        ...current,
        prefs: {
          ...current.prefs,
          step,
          completedAt: null,
          dismissedAt: null,
        },
      }))
    } else {
      startOnboardingSimulation({ scenario: draftScenario, step })
    }
    openStep(step)
  }

  const replayOnAccount = async () => {
    setBusy(true)
    try {
      stopOnboardingSimulation()
      await saveOnboardingPrefs(queryClient, startOnboardingPrefs())
      openStep('community')
    } catch (error) {
      toast.error(
        error instanceof Error ? error.message : 'Could not reset the flow',
      )
    } finally {
      setBusy(false)
    }
  }

  const resetAccount = async () => {
    setBusy(true)
    try {
      const updated = await changeAccountPrefs(
        (latest) => removeOnboardingPrefsFromPrefs(latest as UserPrefs),
        'onboarding-debug-reset',
        { force: true },
      )
      if (updated)
        syncConsoleAccountAfterMutation(queryClient, { apiResult: updated })
      toast.success('Onboarding progress removed from your account')
    } catch (error) {
      toast.error(
        error instanceof Error ? error.message : 'Could not reset the flow',
      )
    } finally {
      setBusy(false)
    }
  }

  const pickVariant = (value: string) => {
    if (!isOnboardingVariant(value)) return
    setOnboardingVariant(value)
    // Leaving the sign-up flow ends any simulation of it.
    if (value === 'current') stopOnboardingSimulation()
  }

  const pickedOption =
    VARIANT_OPTIONS.find((option) => option.id === variant) ??
    VARIANT_OPTIONS[0]!

  return (
    <div className="space-y-4 px-1 py-1" aria-label="Onboarding">
      <section className="space-y-2 rounded-lg px-3 py-2.5">
        <Label
          htmlFor="onboarding-variant"
          className="text-[13px] font-medium text-foreground"
        >
          Onboarding
        </Label>
        {/*
          Native select: its list opens inside the debug menu, so picking an
          option never reads as a click outside that closes the menu.
        */}
        <select
          id="onboarding-variant"
          value={variant}
          onChange={(event) => pickVariant(event.target.value)}
          disabled={!isCloud}
          className="h-8 w-full cursor-pointer rounded-md border border-border bg-background px-2.5 text-[12px] text-foreground disabled:cursor-not-allowed disabled:opacity-50"
        >
          {VARIANT_OPTIONS.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
        <p className={MUTED}>
          {isCloud
            ? `${pickedOption.description} Saved in this browser only.`
            : 'Self-hosted always uses the classic onboarding: the sign-up flow is Cloud-only.'}
        </p>
      </section>

      {variant === 'signup' ? (
        <>
          <section className="space-y-3 rounded-lg border-t border-[color-mix(in_srgb,var(--network-globe-edge)_20%,var(--border))] px-3 pt-3.5 pb-2.5">
            <div>
              <p className="text-[13px] font-medium text-foreground">
                Simulate a new account
              </p>
              <p className={MUTED}>
                Runs the real /onboarding screens as a brand-new account.
                Progress stays in this browser; the project and API key are
                mocked.
              </p>
            </div>
            <ToggleRow
              id="onboarding-sim-projects"
              label="Organization has projects"
              description="The project step lists existing projects."
              checked={scenario.hasProjects}
              onCheckedChange={(checked) =>
                setScenario({ hasProjects: checked })
              }
            />
            <ToggleRow
              id="onboarding-sim-agent"
              label="Agent already connected"
              description="The MCP section shows Connected."
              checked={scenario.agentConnected}
              onCheckedChange={(checked) =>
                setScenario({ agentConnected: checked })
              }
            />
            <ToggleRow
              id="onboarding-sim-request"
              label="First request received"
              description="The project has had its first API request."
              checked={scenario.firstRequest}
              onCheckedChange={(checked) =>
                setScenario({ firstRequest: checked })
              }
            />
            <div className="space-y-1.5">
              <p className="text-[11px] font-medium text-foreground">
                Open step
              </p>
              <div className="flex flex-wrap gap-1.5">
                {ONBOARDING_STEPS.map((step, index) => {
                  const current =
                    simulation &&
                    !simulation.prefs.completedAt &&
                    !simulation.prefs.dismissedAt &&
                    simulation.prefs.step === step
                  return (
                    <button
                      key={step}
                      type="button"
                      onClick={() => simulateFrom(step)}
                      className={cn(
                        'rounded-md border px-2 py-1 text-[11px] transition-colors',
                        current
                          ? 'border-[var(--network-globe-edge)] text-foreground'
                          : 'border-[color-mix(in_srgb,var(--network-globe-edge)_25%,var(--border))] text-[var(--network-globe-edge)] hover:text-foreground',
                      )}
                    >
                      {index + 1}. {STEP_LABELS[step]}
                    </button>
                  )
                })}
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                size="sm"
                className="h-8 flex-1 text-[12px]"
                onClick={() => {
                  startOnboardingSimulation({ scenario })
                  openStep('community')
                }}
              >
                {simulation ? 'Restart simulation' : 'Start simulation'}
              </Button>
              {simulation ? (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="h-8 text-[12px]"
                  onClick={() => stopOnboardingSimulation()}
                >
                  Stop
                </Button>
              ) : null}
            </div>
            {simulation ? (
              <p className={MUTED}>
                Simulation: {describeProgress(simulation.prefs)}
                {describeAnswers(simulation.prefs)
                  ? ` · ${describeAnswers(simulation.prefs)}`
                  : ''}
              </p>
            ) : null}
          </section>

          <section className="space-y-3 rounded-lg border-t border-[color-mix(in_srgb,var(--network-globe-edge)_20%,var(--border))] px-3 pt-3.5 pb-2.5">
            <div>
              <p className="text-[13px] font-medium text-foreground">
                Your account
              </p>
              <p className={MUTED}>{describeProgress(accountPrefs)}</p>
              {describeAnswers(accountPrefs) ? (
                <p className={MUTED}>{describeAnswers(accountPrefs)}</p>
              ) : null}
              <p className={MUTED}>
                {due
                  ? 'Opens on the next visit to the organization overview.'
                  : accountPrefs.completedAt || accountPrefs.dismissedAt
                    ? 'Finished, so it does not open again. Replay to walk through it.'
                    : 'Not due: only accounts under 3 days old, or with an unfinished flow, are sent here.'}
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-8 flex-1 text-[12px]"
                disabled={busy || !accountCache}
                onClick={() => void replayOnAccount()}
              >
                Replay on my account
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-8 text-[12px]"
                disabled={busy || !accountPrefs.startedAt}
                onClick={() => void resetAccount()}
              >
                Reset
              </Button>
            </div>
            <p className={MUTED}>
              Replay writes to your account prefs, and step 4 creates a real
              project unless you pick an existing one.
            </p>
          </section>
        </>
      ) : null}
    </div>
  )
}

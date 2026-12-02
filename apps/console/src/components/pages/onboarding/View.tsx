import { useCallback, useEffect, useRef } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useAnalytics } from '@/hooks/use-analytics'
import { useT } from '@/lib/i18n/translate'
import type { ConsoleAccountCache } from '@/lib/react-query/hooks/auth'
import {
  ONBOARDING_EVENTS,
  type OnboardingTrack,
} from '@/lib/onboarding/analytics'
import { useOnboardingPrefs } from '@/lib/react-query/hooks/onboarding-flow'
import { useOnboardingVariant } from '@/lib/onboarding/variant'
import type { OnboardingPrefs } from '@/lib/user-prefs-keys'
import {
  getNextOnboardingStep,
  getPreviousOnboardingStep,
  resolveOnboardingStep,
  shouldOpenOnboarding,
  startOnboardingPrefs,
  ONBOARDING_PATH,
  type OnboardingBuildPath,
  type OnboardingStepId,
} from '@/lib/onboarding/flow'
import { CommunityStep } from './_components/CommunityStep'
import { ConnectStep } from './_components/ConnectStep'
import { ProjectStep } from './_components/ProjectStep'
import { RoleStep } from './_components/RoleStep'
import { SimulationNotice } from './_components/SimulationNotice'
import { SourceStep } from './_components/SourceStep'
import type { OnboardingFrame, OnboardingStepProps } from './_components/types'

/**
 * Onboarding flow for new accounts: community, how they found Appwrite, role,
 * first project, and connecting an agent or SDK. Opens after sign-up and
 * email verification; resumes from account prefs until finished or left.
 */
export function View({
  orgId,
  step: stepFromUrl,
}: {
  orgId: string | null
  step?: OnboardingStepId
}) {
  const t = useT()
  const navigate = useNavigate()
  const { account } = useAuth()
  const analytics = useAnalytics()
  const variant = useOnboardingVariant()
  const { prefs, simulated, simulation, update } = useOnboardingPrefs(
    account as ConsoleAccountCache | undefined,
  )

  const step = stepFromUrl ?? resolveOnboardingStep(prefs)

  // Live accounts record that the flow started, so it resumes after a reload
  // or sign-in until they finish or leave it. Only accounts the flow is due
  // for are written: a simulation that stops here never touches real prefs.
  // The account can load after the first render, so keep checking until it
  // is due instead of deciding once.
  const startWrittenRef = useRef(false)
  useEffect(() => {
    if (startWrittenRef.current || simulated || !account || prefs.startedAt) {
      return
    }
    const due = shouldOpenOnboarding(
      account as Parameters<typeof shouldOpenOnboarding>[0],
      variant,
    )
    if (!due) return
    startWrittenRef.current = true
    update({ ...startOnboardingPrefs(), step })
  }, [account, variant, prefs.startedAt, simulated, step, update])

  const track: OnboardingTrack = useCallback(
    (event, props = {}) => {
      analytics.track(event, { step, preview: simulated, ...props })
    },
    [analytics, simulated, step],
  )

  const openTrackedRef = useRef(false)
  const viewedStepRef = useRef<OnboardingStepId | null>(null)
  useEffect(() => {
    if (!account) return
    if (!openTrackedRef.current) {
      openTrackedRef.current = true
      track(ONBOARDING_EVENTS.opened)
    }
    if (viewedStepRef.current !== step) {
      viewedStepRef.current = step
      track(ONBOARDING_EVENTS.stepViewed)
    }
  }, [account, step, track])

  const goToStep = useCallback(
    (next: OnboardingStepId, patch?: Partial<OnboardingPrefs>) => {
      update({ ...patch, step: next })
      navigate({
        to: ONBOARDING_PATH,
        search: { step: next, ...(orgId ? { org: orgId } : {}) },
      })
    },
    [navigate, orgId, update],
  )

  const goNext = useCallback(
    (patch?: Partial<OnboardingPrefs>) => {
      const next = getNextOnboardingStep(step)
      if (next) goToStep(next, patch)
      else if (patch) update(patch)
    },
    [goToStep, step, update],
  )

  const previous = getPreviousOnboardingStep(step)

  const openConsole = useCallback(
    (projectId: string | null) => {
      if (projectId && !simulated) {
        navigate({ to: '/projects/$projectId', params: { projectId } })
        return
      }
      if (orgId) {
        navigate({ to: '/organizations/$orgId', params: { orgId } })
        return
      }
      navigate({ to: '/' })
    },
    [navigate, orgId, simulated],
  )

  const finish = useCallback(
    (path: OnboardingBuildPath | null) => {
      track(ONBOARDING_EVENTS.completed, {
        path: path ?? 'none',
        sdk: path === 'sdk' ? (prefs.sdk ?? undefined) : undefined,
        source: prefs.source ?? undefined,
        audience: prefs.role ?? undefined,
      })
      update({ completedAt: new Date().toISOString(), path })
      if (simulated) {
        toast.success('Simulation complete. Nothing was saved to your account.')
      } else {
        toast.success(t("You're all set. Happy building!"))
      }
      openConsole(prefs.projectId)
    },
    [
      openConsole,
      prefs.projectId,
      prefs.role,
      prefs.sdk,
      prefs.source,
      simulated,
      t,
      track,
      update,
    ],
  )

  const frame: OnboardingFrame = {
    onBack: previous ? () => goToStep(previous) : undefined,
    notice: simulation ? (
      <SimulationNotice simulation={simulation} />
    ) : undefined,
  }

  const stepProps: OnboardingStepProps = {
    frame,
    prefs,
    update,
    goNext,
    track,
  }

  switch (step) {
    case 'community':
      return (
        <CommunityStep {...stepProps} orgId={orgId} simulation={simulation} />
      )
    case 'source':
      return <SourceStep {...stepProps} />
    case 'role':
      return <RoleStep {...stepProps} />
    case 'project':
      return (
        <ProjectStep {...stepProps} orgId={orgId} simulation={simulation} />
      )
    case 'connect':
      return (
        <ConnectStep {...stepProps} simulation={simulation} onFinish={finish} />
      )
  }
}

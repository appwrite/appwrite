import type { ReactNode } from 'react'
import type { OnboardingTrack } from '@/lib/onboarding/analytics'
import type { OnboardingPrefs } from '@/lib/user-prefs-keys'

/** Frame controls every step passes to `OnboardingShell`. */
export type OnboardingFrame = {
  /** Undefined on the first step. */
  onBack?: () => void
  /** Debug simulation banner. */
  notice?: ReactNode
  /** Credits still pending, in the header on every step. */
  credits?: ReactNode
}

export type OnboardingStepProps = {
  frame: OnboardingFrame
  prefs: OnboardingPrefs
  /** Save answers without moving on. */
  update: (patch: Partial<OnboardingPrefs>) => void
  /** Save answers and open the next step. */
  goNext: (patch?: Partial<OnboardingPrefs>) => void
  /** Record an onboarding event; `step` and `preview` are added. */
  track: OnboardingTrack
}

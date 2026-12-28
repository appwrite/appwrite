import { useState } from 'react'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import { ONBOARDING_ROLES } from '@/lib/onboarding/options'
import { OptionRows } from './OptionRows'
import { OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

/**
 * Step 3: the account's role (required), so examples, docs, and later
 * onboarding fit the work they do.
 */
export function RoleStep({ frame, prefs, goNext, track }: OnboardingStepProps) {
  const t = useT()
  const [role, setRole] = useState<string | null>(prefs.role)

  const handleContinue = () => {
    if (!role) return
    track(ONBOARDING_EVENTS.audienceSelected, { audience: role })
    goNext({ role })
  }

  return (
    <OnboardingShell
      step="role"
      title={t('Who are you building for?')}
      description={t(
        'Pick the closest fit so we can tailor examples and docs to your work.',
      )}
      onBack={frame.onBack}
      notice={frame.notice}
      credits={frame.credits}
      primary={{
        label: t('Continue'),
        onClick: handleContinue,
        disabled: !role,
        disabledReason: t('Pick the closest fit to continue'),
      }}
    >
      <OptionRows
        label={t('Who are you building for?')}
        options={ONBOARDING_ROLES}
        value={role}
        onChange={setRole}
      />
    </OnboardingShell>
  )
}

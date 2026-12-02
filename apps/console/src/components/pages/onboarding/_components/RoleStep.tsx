import { useState } from 'react'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import { ONBOARDING_BUILDING, ONBOARDING_ROLES } from '@/lib/onboarding/options'
import { OptionChips, OptionRows } from './OptionRows'
import { OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

/**
 * Step 3: the account's role (required) and what it builds (optional), so
 * examples, docs, and later onboarding fit the work they do.
 */
export function RoleStep({ frame, prefs, goNext, track }: OnboardingStepProps) {
  const t = useT()
  const [role, setRole] = useState<string | null>(prefs.role)
  const [building, setBuilding] = useState<string[]>(prefs.building)

  const handleContinue = () => {
    if (!role) return
    track(ONBOARDING_EVENTS.audienceSelected, { audience: role })
    for (const item of building) {
      track(ONBOARDING_EVENTS.buildingSelected, { building: item })
    }
    goNext({ role, building })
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
      primary={{
        label: t('Continue'),
        onClick: handleContinue,
        disabled: !role,
        disabledReason: t('Pick the closest fit to continue'),
      }}
    >
      <div className="space-y-8">
        <OptionRows
          label={t('Who are you building for?')}
          options={ONBOARDING_ROLES}
          value={role}
          onChange={setRole}
        />
        <section className="space-y-3">
          <div className="space-y-1">
            <h2 className="text-[15px] font-semibold text-foreground">
              {t('What are you building?')}
            </h2>
            <p className="text-[12px] text-muted-foreground">
              {t('Optional. Pick all that apply.')}
            </p>
          </div>
          <OptionChips
            label={t('What are you building?')}
            options={ONBOARDING_BUILDING}
            value={building}
            onToggle={(id) =>
              setBuilding((current) =>
                current.includes(id)
                  ? current.filter((item) => item !== id)
                  : [...current, id],
              )
            }
          />
        </section>
      </div>
    </OnboardingShell>
  )
}

import { useState } from 'react'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import { ONBOARDING_DETAIL_MAX_LENGTH } from '@/lib/user-prefs-keys'
import {
  findOnboardingOption,
  ONBOARDING_SOURCES,
} from '@/lib/onboarding/options'
import { OptionRows } from './OptionRows'
import { OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

/**
 * Step 2: where the account first heard about Appwrite. AI assistants and
 * coding agents also ask for the prompt that surfaced Appwrite, which shows
 * what people search for before they find us. The prompt stays in account
 * prefs; analytics only get the source id.
 */
export function SourceStep({
  frame,
  prefs,
  goNext,
  track,
}: OnboardingStepProps) {
  const t = useT()
  const [source, setSource] = useState<string | null>(prefs.source)
  const [detail, setDetail] = useState(prefs.sourceDetail ?? '')

  const selected = findOnboardingOption(ONBOARDING_SOURCES, source)
  const asksForText = !!selected?.askPrompt || !!selected?.askDetail

  const handleContinue = () => {
    if (!source) {
      track(ONBOARDING_EVENTS.stepSkipped)
      goNext()
      return
    }
    const trimmed = detail.trim()
    track(ONBOARDING_EVENTS.sourceSelected, {
      source,
      withPrompt: asksForText && trimmed.length > 0,
    })
    goNext({
      source,
      sourceDetail: asksForText && trimmed ? trimmed : null,
    })
  }

  return (
    <OnboardingShell
      step="source"
      title={t('How did you first hear about us?')}
      description={t('Help us understand how developers discover Appwrite.')}
      badge="optional"
      onBack={frame.onBack}
      notice={frame.notice}
      onSkip={() => {
        track(ONBOARDING_EVENTS.stepSkipped)
        goNext()
      }}
      primary={{ label: t('Continue'), onClick: handleContinue }}
    >
      <OptionRows
        label={t('How did you first hear about us?')}
        options={ONBOARDING_SOURCES}
        value={source}
        onChange={(id) => {
          if (id !== source) setDetail('')
          setSource(id)
        }}
        renderInline={(option) =>
          option.askDetail ? (
            <Input
              value={detail}
              onChange={(event) => setDetail(event.target.value)}
              maxLength={ONBOARDING_DETAIL_MAX_LENGTH}
              placeholder={t('Please specify')}
              aria-label={t('Please specify')}
              className="h-8 max-w-[240px] text-[13px]"
              autoFocus
            />
          ) : null
        }
        renderExpanded={(option) =>
          option.askPrompt ? (
            <div className="space-y-2">
              <p className="text-[12px] text-muted-foreground">
                {t(
                  'What did you ask it? Paste your prompt if you have it (optional).',
                )}
              </p>
              <Textarea
                value={detail}
                onChange={(event) => setDetail(event.target.value)}
                maxLength={ONBOARDING_DETAIL_MAX_LENGTH}
                rows={3}
                placeholder={t(
                  'e.g. best open source backend for a Next.js app with auth and a database',
                )}
                aria-label={t('Your prompt')}
                className="resize-none text-[13px]"
                autoFocus
              />
            </div>
          ) : null
        }
      />
    </OnboardingShell>
  )
}

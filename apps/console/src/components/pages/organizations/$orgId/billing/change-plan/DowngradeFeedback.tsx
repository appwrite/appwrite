import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useT } from '@/lib/i18n/translate'

const SCORES = [1, 2, 3, 4, 5]

/** Below this, or a single word, the comment is too vague to act on. */
const MIN_DETAIL_LENGTH = 10

export interface DowngradeFeedbackDraft {
  message: string
  /** Likelihood to recommend Appwrite, 1 to 5. Optional. */
  score: number | null
}

interface DowngradeFeedbackProps {
  value: DowngradeFeedbackDraft
  onChange: (value: DowngradeFeedbackDraft) => void
}

/** Whether a comment is too short to act on. A nudge, never a block. */
export function isVagueFeedback(message: string): boolean {
  const text = message.trim()
  if (text.length === 0) return false
  if (text.length < MIN_DETAIL_LENGTH) return true
  if (text.includes(' ')) return false
  // Japanese and Chinese have no spaces between words. Without Segmenter,
  // skip the nudge rather than flag them.
  if (typeof Intl.Segmenter !== 'function') return false
  let words = 0
  for (const { isWordLike } of new Intl.Segmenter(undefined, {
    granularity: 'word',
  }).segment(text)) {
    if (isWordLike && ++words > 1) return false
  }
  return true
}

/**
 * Why a paid organization moves to Free, and an optional likelihood to
 * recommend Appwrite.
 */
export function DowngradeFeedback({ value, onChange }: DowngradeFeedbackProps) {
  const t = useT()
  const vague = isVagueFeedback(value.message)

  return (
    <div className="space-y-6">
      <div>
        <Label className="mb-2 block">{t('Feedback')}</Label>
        <p className="mb-4 text-[13px] text-muted-foreground">
          {t(
            "What wasn't working for you? Please share anything that influenced your decision to downgrade. This feedback helps us improve the platform.",
          )}
        </p>
        <Label htmlFor="downgrade-message" className="text-[13px] font-medium">
          {t('Your feedback')} <span className="text-destructive">*</span>
        </Label>
        <Textarea
          id="downgrade-message"
          value={value.message}
          onChange={(event) =>
            onChange({ ...value, message: event.target.value })
          }
          placeholder={t(
            'Please share anything that influenced your decision to downgrade...',
          )}
          aria-describedby={vague ? 'downgrade-message-hint' : undefined}
          className="mt-2 min-h-[100px]"
          required
        />
        {vague && (
          <p
            id="downgrade-message-hint"
            className="mt-1.5 text-[13px] text-amber-700 dark:text-amber-400"
          >
            {t(
              'Could you add a bit more detail? A sentence on what went wrong helps us fix it.',
            )}
          </p>
        )}
      </div>

      <fieldset>
        <legend className="mb-3 text-[13px] font-medium">
          {t('How likely are you to recommend Appwrite to someone else?')}{' '}
          <span className="font-normal text-muted-foreground">
            {t('(optional)')}
          </span>
        </legend>
        <ToggleGroup
          type="single"
          variant="outline"
          value={value.score === null ? '' : String(value.score)}
          onValueChange={(next) =>
            onChange({ ...value, score: next === '' ? null : Number(next) })
          }
          className="w-full"
        >
          {SCORES.map((score) => (
            <ToggleGroupItem
              key={score}
              value={String(score)}
              className="text-[13px]"
            >
              {score}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="mt-1.5 flex justify-between text-[12px] text-muted-foreground">
          <span>{t('Not likely')}</span>
          <span>{t('Very likely')}</span>
        </div>
      </fieldset>
    </div>
  )
}

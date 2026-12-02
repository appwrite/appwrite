import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Textarea } from '@/components/ui/textarea'
import {
  DELETION_REASON_LABELS,
  DELETION_REASON_PROMPTS,
  DELETION_REASONS,
  type DeletionFeedbackDraft,
  type DeletionReason,
  MAX_DELETION_FEEDBACK_LENGTH,
  MIN_DELETION_FEEDBACK_LENGTH,
} from '@/lib/feedback'
import { useT } from '@/lib/i18n/translate'

interface DeletionFeedbackProps {
  value: DeletionFeedbackDraft
  onChange: (value: DeletionFeedbackDraft) => void
}

/**
 * Reason and comment the Console asks for before an account or organization
 * is deleted. Both are required; see `isDeletionFeedbackReady`.
 */
export function DeletionFeedback({ value, onChange }: DeletionFeedbackProps) {
  const t = useT()
  const length = value.message.trim().length
  const tooShort = length > 0 && length < MIN_DELETION_FEEDBACK_LENGTH

  return (
    <div className="space-y-4">
      <RadioGroup
        value={value.reason ?? ''}
        onValueChange={(reason) =>
          onChange({ ...value, reason: reason as DeletionReason })
        }
        className="gap-1.5"
        aria-label={t('Reason for leaving')}
      >
        {DELETION_REASONS.map((reason) => (
          <Label
            key={reason}
            htmlFor={`deletion-reason-${reason}`}
            className="flex cursor-pointer items-center gap-3 rounded-lg border border-border px-3 py-2.5 text-[13px] font-normal text-foreground transition-colors hover:bg-muted/40 has-[[data-state=checked]]:border-foreground/30 has-[[data-state=checked]]:bg-muted/50"
          >
            <RadioGroupItem id={`deletion-reason-${reason}`} value={reason} />
            {t(DELETION_REASON_LABELS[reason])}
          </Label>
        ))}
      </RadioGroup>

      <div>
        <Label
          htmlFor="deletion-feedback-message"
          className="text-[13px] font-medium"
        >
          {t('Tell us more')}
        </Label>
        <Textarea
          id="deletion-feedback-message"
          value={value.message}
          onChange={(event) =>
            onChange({ ...value, message: event.target.value })
          }
          maxLength={MAX_DELETION_FEEDBACK_LENGTH}
          placeholder={t(
            value.reason
              ? DELETION_REASON_PROMPTS[value.reason]
              : 'What could we have done better?',
          )}
          className="mt-2 min-h-[96px] text-[13px]"
        />
        <p className="mt-1.5 text-[12px] text-muted-foreground">
          {tooShort
            ? t('Write a few more words so we can act on it.')
            : t('Your feedback goes straight to the Appwrite team.')}
        </p>
      </div>
    </div>
  )
}

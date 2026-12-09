import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { MAX_DELETION_FEEDBACK_LENGTH } from '@/lib/feedback'
import { useT } from '@/lib/i18n/translate'

interface DeletionFeedbackProps {
  value: string
  onChange: (value: string) => void
}

/**
 * The comment the Console asks for before an account or organization is
 * deleted. It is optional: nothing is filed when it is left empty.
 */
export function DeletionFeedback({ value, onChange }: DeletionFeedbackProps) {
  const t = useT()

  return (
    <div>
      <Label
        htmlFor="deletion-feedback-message"
        className="text-[13px] font-medium"
      >
        {t('Feedback')}{' '}
        <span className="font-normal text-muted-foreground">
          {t('(optional)')}
        </span>
      </Label>
      <Textarea
        id="deletion-feedback-message"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        maxLength={MAX_DELETION_FEEDBACK_LENGTH}
        placeholder={t('What could we have done better?')}
        className="mt-2 min-h-[120px] text-[13px]"
      />
    </div>
  )
}

import { useState } from 'react'
import { Check } from 'lucide-react'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { trackEvent } from '@/lib/analytics'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  isRoadmapFeedbackReady,
  MAX_ROADMAP_ANSWER_LENGTH,
  submitRoadmapFeedback,
  type RoadmapFeedbackAnswers,
} from '@/lib/feedback'
import { GrowthError } from '@/lib/growth'
import { useT } from '@/lib/i18n/translate'

type RoadmapFeedbackProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** The Pro organization the answers are filed under. */
  organizationId?: string
  onSubmitted: () => void
}

/**
 * The questions, in the order they are asked. Each one is open and optional,
 * with no examples, options or ratings, so nothing on the form steers the
 * answer toward a feature or a mood.
 */
const QUESTIONS: { id: keyof RoadmapFeedbackAnswers; label: string }[] = [
  {
    id: 'useful',
    label: 'What in Appwrite was most useful to you in 2026?',
  },
  {
    id: 'missing',
    label: 'What is missing, or harder than it should be?',
  },
  {
    id: 'priority',
    label: 'If we could build or fix one thing in 2027, what should it be?',
  },
]

/** Asks a long-standing Pro customer what the 2027 roadmap should hold. */
export function RoadmapFeedback({
  open,
  onOpenChange,
  organizationId,
  onSubmitted,
}: RoadmapFeedbackProps) {
  const t = useT()
  const { account } = useAuth()
  const [answers, setAnswers] = useState<RoadmapFeedbackAnswers>({
    useful: '',
    missing: '',
    priority: '',
  })
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [submitted, setSubmitted] = useState(false)

  const email = account?.email?.trim() ?? ''
  const canSubmit = isRoadmapFeedbackReady(answers) && email.length > 0

  const handleSubmit = async () => {
    if (!canSubmit) return

    setIsSubmitting(true)
    try {
      await submitRoadmapFeedback({
        answers,
        email,
        name: account?.name,
        organizationId,
        route: window.location.pathname,
      })
      trackEvent('Form Submitted', { form: 'roadmap-feedback' })
      setSubmitted(true)
      onSubmitted()
    } catch (error) {
      // API messages are dynamic, so only the rate limit and fallback copy go through t().
      toast.error(
        error instanceof GrowthError
          ? error.isRateLimited
            ? t(error.message)
            : error.message
          : t('Failed to submit feedback'),
      )
    } finally {
      setIsSubmitting(false)
    }
  }

  if (submitted) {
    return (
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="p-0 sm:max-w-md">
          <DialogHeader className="items-center px-6 pt-8 pb-4 text-center sm:text-center">
            <div className="mb-2 flex size-10 items-center justify-center rounded-full bg-muted">
              <Check className="size-5 text-foreground" aria-hidden />
            </div>
            <DialogTitle>{t('Thank you!')}</DialogTitle>
            <DialogDescription className="mt-2 text-[13px]">
              {t('Your answers have been sent to the Appwrite team.')}
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              className="h-9 text-[13px]"
              onClick={() => onOpenChange(false)}
            >
              {t('Close')}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    )
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!isSubmitting) onOpenChange(next)
      }}
    >
      {/* The answers scroll between a pinned header and footer on short screens. */}
      <DialogContent className="max-h-[90dvh] grid-rows-[auto_auto_minmax(0,1fr)_auto] p-0 sm:max-w-lg">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Help shape the 2027 roadmap')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t('Every question is optional, and candid answers help us most.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-5 overflow-y-auto px-6 pt-0 pb-4">
          {QUESTIONS.map((question) => {
            const fieldId = `roadmap-feedback-${question.id}`
            return (
              <div key={question.id}>
                <Label htmlFor={fieldId} className="text-[13px] font-medium">
                  {t(question.label)}
                </Label>
                <Textarea
                  id={fieldId}
                  value={answers[question.id]}
                  onChange={(event) =>
                    setAnswers((current) => ({
                      ...current,
                      [question.id]: event.target.value,
                    }))
                  }
                  maxLength={MAX_ROADMAP_ANSWER_LENGTH}
                  className="mt-2 max-h-48 min-h-[88px] text-[13px]"
                />
              </div>
            )
          })}
          <p className="text-[12px] text-muted-foreground">
            {t(
              'Your answers are sent to the Appwrite team with your account email.',
            )}
          </p>
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            className="h-9 text-[13px]"
            disabled={isSubmitting}
            onClick={() => onOpenChange(false)}
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            className="h-9 text-[13px]"
            disabled={!canSubmit || isSubmitting}
            onClick={handleSubmit}
            {...analyticsAttrs('roadmap-feedback-submit')}
          >
            {t('Submit feedback')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

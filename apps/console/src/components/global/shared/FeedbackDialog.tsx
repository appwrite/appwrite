import { useState } from 'react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import {
  FeedbackForm,
  type FeedbackFormContext,
} from '@/components/global/shared/FeedbackForm'
import { useT } from '@/lib/i18n/translate'

type FeedbackDialogProps = FeedbackFormContext & {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** The feedback form, opened from the account menu. */
export function FeedbackDialog({
  open,
  onOpenChange,
  source = 'n/a',
  orgId = '',
  projectId = '',
}: FeedbackDialogProps) {
  const t = useT()
  const [formKey, setFormKey] = useState(0)

  const handleOpenChange = (next: boolean) => {
    onOpenChange(next)
    // Start blank next time, once the close animation is over.
    if (!next) setTimeout(() => setFormKey((k) => k + 1), 200)
  }

  const handleSubmitted = () => {
    setTimeout(() => handleOpenChange(false), 1500)
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="overlay-scrollbar max-h-[85dvh] gap-0 overflow-x-hidden overflow-y-auto overscroll-contain p-0 sm:max-w-sm">
        <DialogTitle className="sr-only">{t('Send feedback')}</DialogTitle>
        <FeedbackForm
          key={formKey}
          source={source}
          orgId={orgId}
          projectId={projectId}
          onSubmitted={handleSubmitted}
        />
      </DialogContent>
    </Dialog>
  )
}

import { AlertCircle } from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import type { RegistrantVerification } from '@/lib/domains/registrant-verification'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** Asks for the registrant's email verification before the domain is suspended. */
export function RegistrantVerificationBanner({
  verification,
}: {
  verification: RegistrantVerification
}) {
  const t = useT()
  const { email, deadline, overdue } = verification
  const description = overdue
    ? t(
        'A verification link was sent to {email} and was due by {date}. The domain can be suspended until the link is opened.',
      )
    : t(
        'A verification link was sent to {email}. Open it by {date}, or the domain can be suspended.',
      )

  return (
    <div
      className={cn(
        'border-b border-border',
        overdue ? 'bg-red-500/5' : 'bg-amber-500/5',
      )}
    >
      <div className="mx-auto w-full max-w-7xl px-4 py-3 sm:px-6">
        <Alert
          variant="default"
          className={cn(
            'bg-transparent',
            overdue ? 'border-red-500/30' : 'border-amber-500/30',
          )}
        >
          <AlertCircle
            className={cn(
              'h-4 w-4 shrink-0',
              overdue ? 'text-red-500' : 'text-amber-500',
            )}
          />
          <div className="min-w-0 flex-1">
            <AlertTitle
              className={cn(
                'text-[13px] font-medium',
                overdue
                  ? 'text-red-600 dark:text-red-400'
                  : 'text-amber-600 dark:text-amber-400',
              )}
            >
              {overdue
                ? t('Registrant verification overdue')
                : t("Verify the registrant's email address")}
            </AlertTitle>
            <AlertDescription
              className={cn(
                'text-[12px]',
                overdue
                  ? 'text-red-600/80 dark:text-red-400/80'
                  : 'text-amber-600/80 dark:text-amber-400/80',
              )}
            >
              <span className="break-words">
                {description
                  .replace('{email}', email)
                  .replace(
                    '{date}',
                    formatLocalizedDate(deadline, 'MMM d, yyyy'),
                  )}
              </span>
            </AlertDescription>
          </div>
        </Alert>
      </div>
    </div>
  )
}

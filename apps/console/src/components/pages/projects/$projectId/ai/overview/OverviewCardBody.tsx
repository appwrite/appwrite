import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/**
 * The body of an overview card that has no rows to show: loading, a failed
 * request with a retry, or nothing yet.
 */
export function OverviewCardBody({
  isLoading,
  error,
  errorTitle,
  onRetry,
  emptyTitle,
  emptyDescription,
}: {
  isLoading: boolean
  error: unknown
  errorTitle: string
  onRetry: () => void
  emptyTitle: string
  emptyDescription?: string
}) {
  const t = useT()

  if (isLoading) {
    return (
      <div
        className="space-y-3 px-6 py-5"
        aria-busy="true"
        aria-label={t('Loading')}
      >
        {Array.from({ length: 3 }).map((_, index) => (
          <div key={index} className="flex items-center gap-3">
            <span className="h-7 w-7 shrink-0 animate-pulse rounded-md bg-muted" />
            <span className="h-3 w-32 animate-pulse rounded bg-muted" />
            <span className="ms-auto h-3 w-12 animate-pulse rounded bg-muted" />
          </div>
        ))}
      </div>
    )
  }

  if (error) {
    return (
      <div className="flex min-h-[148px] flex-1 flex-col items-center justify-center gap-3 px-6 py-6 text-center">
        <div>
          <p className="text-[13px] font-medium text-foreground">
            {errorTitle}
          </p>
          <p className="mx-auto mt-1 max-w-sm text-[12px] text-muted-foreground">
            {getErrorMessage(
              error,
              t('Something went wrong. Please try again.'),
            )}
          </p>
        </div>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 text-[13px]"
          onClick={onRetry}
        >
          {t('Try again')}
        </Button>
      </div>
    )
  }

  return (
    <div className="flex min-h-[148px] flex-1 flex-col items-center justify-center px-6 py-6 text-center">
      <p className="text-[13px] font-medium text-foreground">{emptyTitle}</p>
      {emptyDescription ? (
        <p className="mx-auto mt-1 max-w-sm text-[12px] text-muted-foreground">
          {emptyDescription}
        </p>
      ) : null}
    </div>
  )
}

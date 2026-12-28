import { AlertCircle } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/** The database failed to load, so a settings section has nothing to show. */
export function MongoSettingsError({
  error,
  retrying,
  onRetry,
}: {
  error: unknown
  retrying: boolean
  onRetry: () => void
}) {
  const t = useT()
  return (
    <EmptyState
      icon={AlertCircle}
      title={t('Database settings could not be loaded')}
      description={getErrorMessage(error, t('Something went wrong'))}
      variant="card"
      iconSize="md"
      action={
        <Button
          variant="outline"
          size="sm"
          className="h-8 text-[12px]"
          onClick={onRetry}
          disabled={retrying}
        >
          {t('Retry')}
        </Button>
      }
    />
  )
}

import { useT } from '@/lib/i18n/translate'

export function MongoSettingsLoading() {
  const t = useT()
  return (
    <div className="rounded-xl border border-border bg-card/50 py-12 text-center">
      <p className="text-[13px] text-muted-foreground">
        {t('Loading settings...')}
      </p>
    </div>
  )
}

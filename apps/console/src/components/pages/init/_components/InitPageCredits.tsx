import { Heart } from 'lucide-react'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useT } from '@/lib/i18n/translate'

const APPWRITE_PRESENCES_DOCS_URL = '/docs/apis/realtime/presences'

const CREDIT_LINE_CLASS = 'text-[12px] leading-relaxed text-muted-foreground'
const CREDIT_LINK_CLASS = 'link-neutral'

interface InitPageCreditsProps {
  showPresenceCredit?: boolean
}

export function InitPageCredits({
  showPresenceCredit = false,
}: InitPageCreditsProps) {
  const t = useT()
  return (
    <div className="space-y-2 text-center">
      <p className="flex items-center justify-center gap-1.5 text-[13px] text-muted-foreground">
        {t('Built with love')}
        <Heart className="size-3.5 shrink-0 fill-current text-muted-foreground" aria-hidden />
        {t('for the Appwrite community')}
      </p>
      {showPresenceCredit ? (
        <p className={CREDIT_LINE_CLASS}>
          {t('Realtime powered by')}{' '}
          <DocsRouteLink href={APPWRITE_PRESENCES_DOCS_URL} className={CREDIT_LINK_CLASS}>
            Appwrite Presences
          </DocsRouteLink>
        </p>
      ) : null}
    </div>
  )
}

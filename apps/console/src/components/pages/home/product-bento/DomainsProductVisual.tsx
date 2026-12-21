import { Check, Lock } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { MockSearchInput } from './MockSearchInput'
import { productBentoContainer, productBentoIdle } from './MockSyntax'

const RESULTS = [
  { name: 'acme.dev', available: true },
  { name: 'acme.app', available: true },
  { name: 'acme.io', available: true },
  { name: 'acme.cloud', available: true },
  { name: 'acme.com', available: false },
] as const

/** Search a name, pick one, and it is served with TLS from Appwrite DNS. */
export function DomainsProductVisual() {
  const t = useT()
  return (
    <div className="absolute inset-0 flex flex-col overflow-hidden">
      <div className={cn('flex h-full min-h-0 w-full flex-col', productBentoContainer.shell)}>
        <div className={cn(productBentoContainer.header, 'px-2.5 py-2')}>
          <MockSearchInput placeholder={t('Find your domain')} typedText="acme" />
        </div>

        <ul className="space-y-1 p-2.5">
          {RESULTS.map((result, index) => (
            <li
              key={result.name}
              className={cn(
                'flex items-center gap-2 rounded-md border px-2 py-1.5 transition-colors duration-300',
                index === 0
                  ? 'border-border bg-background group-hover:border-[color-mix(in_srgb,var(--brand-cta)_40%,var(--border))]'
                  : 'border-border/60 bg-background',
              )}
              style={{ transitionDelay: `${index * 70}ms` }}
            >
              <span dir="ltr" className={cn('min-w-0 flex-1 truncate font-mono text-[11px]', result.available ? productBentoIdle.text : 'text-muted-foreground/60 line-through')}>
                {result.name}
              </span>
              {result.available ? (
                <span className="flex items-center gap-1 text-[10px] text-muted-foreground">
                  <Check className={cn('size-3', productBentoIdle.emeraldIcon)} aria-hidden />
                  {t('Available')}
                </span>
              ) : (
                <span className="text-[10px] text-muted-foreground/60">{t('Taken')}</span>
              )}
            </li>
          ))}
        </ul>

        <div className="mt-auto flex items-center gap-1.5 border-t border-border px-3 py-2 text-[10px] text-muted-foreground">
          <Lock className={cn('size-3', productBentoIdle.emeraldIcon)} aria-hidden />
          <span>{t('Automatic TLS')}</span>
          <span aria-hidden>·</span>
          <span>{t('Appwrite DNS')}</span>
        </div>
      </div>
    </div>
  )
}

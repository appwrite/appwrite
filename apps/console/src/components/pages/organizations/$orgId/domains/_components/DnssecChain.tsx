import { Check } from 'lucide-react'
import type { DomainDnssec } from '@/lib/domains/dnssec'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const LABELS: Record<DomainDnssec | 'off', string> = {
  off: 'Chain of trust: {domain} is not connected',
  enabling: 'Chain of trust: {domain} is being connected',
  submitted: 'Chain of trust: {domain} is being connected',
  active: 'Chain of trust: {domain} is connected',
  disabling: 'Chain of trust: {domain} is being disconnected',
}

/** How resolvers come to trust the domain: from the DNS root, through its parent. DNSSEC adds the last link. */
export function DnssecChain({
  domain,
  status,
}: {
  domain: string
  status: DomainDnssec | null
}) {
  const t = useT()
  const active = status === 'active'
  const changing = status !== null && !active

  return (
    <div
      role="img"
      aria-label={t(LABELS[status ?? 'off']).replace('{domain}', domain)}
      className="flex items-center gap-2.5 px-6 py-4 text-[12px] text-muted-foreground"
    >
      <Dot />
      <span className="shrink-0">{t('DNS root')}</span>
      <span className="h-px min-w-3 flex-1 bg-muted-foreground/30" />
      <Dot />
      <span dir="ltr" className="shrink-0">
        {domain.slice(domain.indexOf('.'))}
      </span>
      <span className="relative h-px min-w-3 flex-1 overflow-hidden">
        <span
          className={cn(
            'absolute inset-x-0 top-0 border-t border-dashed border-muted-foreground/50 transition-opacity duration-500 motion-reduce:transition-none',
            active && 'opacity-0',
          )}
        />
        <span
          className={cn(
            'absolute inset-0 origin-left bg-green-600 transition-transform duration-500 ease-out motion-reduce:transition-none rtl:origin-right dark:bg-green-500',
            active ? 'scale-x-100' : 'scale-x-0',
          )}
        />
        {changing && (
          <span
            className={cn(
              'absolute inset-y-0 w-1/3 animate-[dnssec-link_2.4s_ease-in-out_infinite] bg-linear-to-r from-transparent via-blue-600 to-transparent motion-reduce:hidden dark:via-blue-400',
              status === 'disabling' && '[animation-direction:reverse]',
            )}
          />
        )}
      </span>
      <Dot active={active} />
      <span dir="ltr" className="min-w-0 truncate text-foreground">
        {domain}
      </span>
    </div>
  )
}

function Dot({ active = false }: { active?: boolean }) {
  return (
    <span
      className={cn(
        'flex size-3.5 shrink-0 items-center justify-center rounded-full border transition-colors duration-500 motion-reduce:transition-none',
        active
          ? 'border-green-600 bg-green-600 dark:border-green-500 dark:bg-green-500'
          : 'border-muted-foreground/50',
      )}
    >
      {active && (
        <Check
          aria-hidden
          className="size-2.5 text-background"
          strokeWidth={3}
        />
      )}
    </span>
  )
}

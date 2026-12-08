import { GitPullRequest } from 'lucide-react'
import { ArtAppwriteMark } from '@/components/pages/products/_components/ArtParts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { productBentoContainer, productBentoIdle } from './MockSyntax'

/** A pull request with the changed line and the finding Reviews left on it. */
export function ReviewsProductVisual() {
  const t = useT()
  return (
    <div className="absolute inset-0 flex flex-col overflow-hidden">
      <div className={cn('flex h-full min-h-0 w-full flex-col', productBentoContainer.shell)}>
        <div className={cn(productBentoContainer.header, 'flex items-center gap-2 px-3 py-2')}>
          <GitPullRequest className={cn('size-3.5 shrink-0', productBentoIdle.emeraldIcon)} aria-hidden />
          <p className={cn('min-w-0 truncate text-[11px] font-medium', productBentoIdle.text)}>
            {t('Retry sign-in with backoff')}
          </p>
          <span dir="ltr" className="ms-auto shrink-0 font-mono text-[10px] text-muted-foreground">
            #482
          </span>
        </div>

        <div dir="ltr" className="border-b border-border py-1 font-mono text-[10px] leading-[18px]">
          <div className="grid grid-cols-[2rem_0.75rem_minmax(0,1fr)] pe-3">
            <span className="pe-2 text-end text-muted-foreground/60">18</span>
            <span />
            <span className="truncate text-muted-foreground">for (let attempt = 0; ; attempt++) {'{'}</span>
          </div>
          <div className="grid grid-cols-[2rem_0.75rem_minmax(0,1fr)] bg-muted-foreground/[0.06] pe-3 transition-colors duration-300 group-hover:bg-emerald-500/[0.08]">
            <span className="pe-2 text-end text-muted-foreground/60">19</span>
            <span className={productBentoIdle.emeraldIcon}>+</span>
            <span className={cn('truncate', productBentoIdle.text)}>{'  '}await signIn(email, password)</span>
          </div>
        </div>

        <div className="p-2.5">
          <div className="rounded-md border border-border bg-background p-2.5 transition-colors duration-300 group-hover:border-[color-mix(in_srgb,var(--brand-cta)_35%,var(--border))]">
            <p className="flex items-center gap-1.5 text-[10px]">
              <ArtAppwriteMark className="size-3 grayscale transition-[filter] duration-300 group-hover:grayscale-0" />
              <span dir="ltr" className="font-semibold text-foreground">appwrite</span>
            </p>
            <p className={cn('mt-1.5 text-[11px] font-medium leading-snug', productBentoIdle.text)}>
              {t('A wrong password retries forever')}
            </p>
            <p className="mt-0.5 text-[10px] leading-snug text-muted-foreground">
              {t('Stop on a 401 and cap the attempts.')}
            </p>
          </div>
          <p className="mt-2 flex items-center gap-1.5 text-[10px] text-muted-foreground">
            <span className="size-1.5 rounded-full bg-muted-foreground transition-colors duration-300 group-hover:bg-rose-500" />
            {t('Changes requested')}
          </p>
        </div>
      </div>
    </div>
  )
}

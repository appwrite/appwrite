import { useState } from 'react'
import { ArrowRight, Bot, Check, Copy } from 'lucide-react'
import { toast } from 'sonner'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { ZERO_COMMAND } from '@/lib/zero/marketing-content'

/**
 * Hero line for agents reading the page: the question, the way in (Zero, no
 * login), and the one command that starts it, copyable in place.
 */
export function HomeAgentZeroFlow({ className }: { className?: string }) {
  const { catalog } = useI18n()
  const copy = catalog.website.home.agentZero
  const t = useT()
  const [copied, setCopied] = useState(false)

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(ZERO_COMMAND)
      setCopied(true)
      toast.success(t('Copied to clipboard'))
      window.setTimeout(() => setCopied(false), 2000)
    } catch {
      toast.error(t('Failed to copy'))
    }
  }

  return (
    <div
      className={cn(
        'inline-flex max-w-full flex-wrap items-center justify-center gap-x-2.5 gap-y-2 rounded-2xl border border-border bg-background/80 p-1.5 ps-3 text-[13px] backdrop-blur-sm sm:flex-nowrap sm:rounded-full',
        className,
      )}
    >
      <span className="flex items-center gap-1.5 text-muted-foreground">
        <Bot className="size-3.5 shrink-0" aria-hidden />
        {copy.question}
      </span>
      <ArrowRight className="size-3.5 shrink-0 text-muted-foreground/60 rtl:-scale-x-100" aria-hidden />
      <MarketingSiteLink
        href="/zero"
        className="font-medium text-foreground underline-offset-4 transition-colors hover:text-[var(--brand-cta)] hover:underline"
        {...analyticsAttrs('home-agent-zero')}
      >
        {copy.action}
      </MarketingSiteLink>
      <span
        dir="ltr"
        className="flex min-w-0 items-center gap-1 rounded-full border border-border bg-muted/40 py-1 ps-3 pe-1"
      >
        <code className="truncate font-mono text-[12px] text-foreground">
          <span className="select-none text-muted-foreground">$ </span>
          {ZERO_COMMAND}
        </code>
        <button
          type="button"
          onClick={() => void handleCopy()}
          aria-label={copied ? t('Copied') : t('Copy')}
          className="flex size-6 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-background hover:text-foreground"
          {...analyticsAttrs('home-agent-zero-copy')}
        >
          {copied ? (
            <Check className="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden />
          ) : (
            <Copy className="size-3.5" aria-hidden />
          )}
        </button>
      </span>
    </div>
  )
}

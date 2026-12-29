import type { LaunchEvent } from '@/lib/init/types'
import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { Ticket } from 'lucide-react'
import { useInitHref } from '@/lib/init/use-init-href'

export function EventCtaButton({
  cta,
  variant,
  size = 'sm',
}: {
  cta: LaunchEvent['primaryCta']
  variant: 'brandCta' | 'outline'
  size?: 'sm' | 'default' | 'lg'
}) {
  const t = useT()
  const showTicketIcon = cta.label.toLowerCase().includes('ticket')
  const resolvedHref = useInitHref(cta.href)

  const content = (
    <>
      {showTicketIcon ? <Ticket className="size-4" /> : null}
      {t(cta.label)}
    </>
  )

  const sizeClass =
    size === 'lg' ? 'h-10 text-[14px]' : size === 'default' ? 'h-9 text-[13px]' : 'h-8 text-[13px]'

  if (cta.to) {
    return (
      <Button variant={variant} size={size} className={sizeClass} asChild>
        <Link
          to={cta.to}
          search={cta.redirect ? { redirect: cta.redirect } : undefined}
        >
          {content}
        </Link>
      </Button>
    )
  }

  if (resolvedHref) {
    const external = cta.external !== false || resolvedHref.external
    return (
      <Button variant={variant} size={size} className={sizeClass} asChild>
        <a
          href={resolvedHref.href}
          target={external ? '_blank' : undefined}
          rel={external ? 'noopener noreferrer' : undefined}
        >
          {content}
        </a>
      </Button>
    )
  }

  return (
    <Button variant={variant} size={size} className={sizeClass}>
      {content}
    </Button>
  )
}

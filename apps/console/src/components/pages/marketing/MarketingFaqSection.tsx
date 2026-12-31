import { useEffect, useId, useLayoutEffect, useRef, useState, type MouseEvent } from 'react'
import { ArrowUpRight, ChevronDown } from 'lucide-react'
import { Link } from '@tanstack/react-router'
import { MarketingSectionHeading, marketingSplitLayoutClassName } from './MarketingSections'
import { useVisitorPricing } from '@/hooks/use-visitor-pricing'
import { useT } from '@/lib/i18n/translate'
import {
  formatPricedText,
  getPriceFadeClassName,
  isPricedText,
  type PricedText,
} from '@/lib/pricing/priced-text'
import { cn } from '@/lib/utils'

export type MarketingFaqLink = {
  label: string
  href: string
}

export type MarketingFaqItem = {
  question: string
  answer: string | PricedText
  links?: MarketingFaqLink[]
}

type MarketingFaqSectionProps = {
  items: MarketingFaqItem[]
  title?: string
  description?: string
}

/**
 * Semantic FAQ accordion driven by CSS grid-rows instead of Radix Accordion
 * with `forceMount`, avoiding ~155ms of synchronous `getBoundingClientRect()` /
 * `getComputedStyle()` forced reflows on initial hydration while keeping every
 * answer in the server-rendered DOM for SEO.
 */
export function MarketingFaqSection({
  items,
  title = 'FAQ',
  description,
}: MarketingFaqSectionProps) {
  const t = useT()
  const { ready, currency } = useVisitorPricing({
    enabled: items.some((item) => isPricedText(item.answer)),
  })
  const baseId = useId()
  const [open, setOpen] = useState('item-0')
  const held = useRef<{ element: HTMLElement; top: number } | null>(null)

  const handleToggle = (value: string, event: MouseEvent<HTMLButtonElement>) => {
    held.current = {
      element: event.currentTarget,
      top: event.currentTarget.getBoundingClientRect().top,
    }
    setOpen((current) => (current === value ? '' : value))
  }

  // Correct before paint. Closing the answer above this question, and the
  // browser's scroll anchoring, both move the question even though its own
  // answer opens underneath it.
  useLayoutEffect(() => {
    const current = held.current
    if (!current) return
    const delta = current.element.getBoundingClientRect().top - current.top
    if (Math.abs(delta) > 0.5) window.scrollBy(0, delta)
  }, [open])

  useEffect(() => {
    const current = held.current
    if (!current) return
    const started = performance.now()
    let frame = 0
    const step = () => {
      const delta = current.element.getBoundingClientRect().top - current.top
      if (Math.abs(delta) > 0.5) window.scrollBy(0, delta)
      if (performance.now() - started < 280) frame = requestAnimationFrame(step)
      else held.current = null
    }
    frame = requestAnimationFrame(step)
    return () => cancelAnimationFrame(frame)
  }, [open])

  return (
    <section className="py-16 sm:py-20">
      <div className="mx-auto w-full max-w-7xl px-4 sm:px-6">
        <div className={marketingSplitLayoutClassName()}>
          <MarketingSectionHeading
            align="left"
            size="md"
            title={title}
            description={description}
          />

          <div className="w-full" data-slot="accordion">
            {items.map((item, index) => {
              const value = `item-${index}`
              const isOpen = open === value
              const triggerId = `${baseId}-trigger-${index}`
              const panelId = `${baseId}-panel-${index}`

              return (
                <div
                  key={item.question}
                  data-slot="accordion-item"
                  data-state={isOpen ? 'open' : 'closed'}
                  className="border-b last:border-b-0"
                >
                  <h3 className="flex">
                    <button
                      id={triggerId}
                      type="button"
                      aria-expanded={isOpen}
                      aria-controls={panelId}
                      data-state={isOpen ? 'open' : 'closed'}
                      onClick={(event) => handleToggle(value, event)}
                      className="focus-visible:border-ring focus-visible:ring-ring/50 flex flex-1 cursor-pointer items-start justify-between gap-4 rounded-md py-5 text-start text-sm font-medium transition-colors outline-none focus-visible:ring-[3px]"
                    >
                      <span className="pe-4 text-[14px] font-medium text-foreground">
                        {t(item.question)}
                      </span>
                      <ChevronDown
                        aria-hidden
                        className={cn(
                          'text-muted-foreground pointer-events-none size-4 shrink-0 translate-y-0.5 transition-transform duration-200',
                          isOpen && 'rotate-180',
                        )}
                      />
                    </button>
                  </h3>

                  <div
                    id={panelId}
                    role="region"
                    aria-labelledby={triggerId}
                    aria-hidden={!isOpen}
                    data-state={isOpen ? 'open' : 'closed'}
                    className={cn(
                      'grid transition-[grid-template-rows,opacity] duration-200 ease-out motion-reduce:transition-none',
                      isOpen
                        ? 'grid-rows-[1fr] opacity-100'
                        : 'pointer-events-none grid-rows-[0fr] opacity-0',
                    )}
                  >
                    <div className="overflow-hidden">
                      <div className="pt-0 pb-4 text-[13px] leading-6 text-muted-foreground">
                        <p
                          className={
                            isPricedText(item.answer)
                              ? getPriceFadeClassName(ready)
                              : undefined
                          }
                        >
                          {formatPricedText(item.answer, currency, t)}
                        </p>
                        {item.links?.length ? (
                          <div className="mt-3 flex flex-wrap gap-x-4 gap-y-2">
                            {item.links.map((link) => {
                              const isAppRoute =
                                link.href.startsWith('/') && !link.href.includes('.')
                              const className =
                                'inline-flex items-center gap-1 font-medium text-foreground transition-colors hover:text-muted-foreground'
                              const label = (
                                <>
                                  {t(link.label)}
                                  <ArrowUpRight className="size-3" aria-hidden />
                                </>
                              )
                              return isAppRoute ? (
                                <Link
                                  key={link.href}
                                  to={link.href}
                                  tabIndex={isOpen ? undefined : -1}
                                  className={className}
                                >
                                  {label}
                                </Link>
                              ) : (
                                <a
                                  key={link.href}
                                  href={link.href}
                                  tabIndex={isOpen ? undefined : -1}
                                  className={className}
                                >
                                  {label}
                                </a>
                              )
                            })}
                          </div>
                        ) : null}
                      </div>
                    </div>
                  </div>
                </div>
              )
            })}
          </div>
        </div>
      </div>
    </section>
  )
}

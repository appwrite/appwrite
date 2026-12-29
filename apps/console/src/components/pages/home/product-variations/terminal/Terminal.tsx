import { useEffect, useRef } from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { useBoardProducts } from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import {
  ProductChips,
  ProductPanes,
  type PaneProps,
} from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { Frame, T } from './tui'
import { SCREENS } from './screens'

function Pane({ product }: PaneProps) {
  const { path, note, View } = SCREENS[product.id]
  return (
    <Frame
      title={
        <>
          <T tone="dim">acme ›</T> {path}
        </>
      }
      note={note}
      className="h-full"
    >
      <div className="relative isolate h-full overflow-hidden px-[2.5ch] py-6 whitespace-pre">
        <View />
      </div>
    </Frame>
  )
}

function Key({ name, label }: { name: string; label: string }) {
  return (
    <span className="whitespace-nowrap">
      <span className="font-semibold text-white">{name}</span> {label}
    </span>
  )
}

/** The platform as a terminal interface. Its menu only switches the screen; `j` and `k` move through it. */
export default function Terminal() {
  const t = useT()
  const { categories, products, copy } = useBoardProducts()
  const { active, setActiveId, getLinkProps } = useProductSelection(products)
  const rootRef = useRef<HTMLElement>(null)
  const isOver = useRef(false)

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey || !rootRef.current) return
      const hasFocus = rootRef.current.contains(document.activeElement)
      if (!hasFocus && !(isOver.current && document.activeElement === document.body)) return
      const step =
        event.key === 'j' || (hasFocus && event.key === 'ArrowDown')
          ? 1
          : event.key === 'k' || (hasFocus && event.key === 'ArrowUp')
            ? -1
            : 0
      const index = products.findIndex((product) => product.id === active?.id)
      if (!step) return
      const next = products[(index + step + products.length) % products.length]
      event.preventDefault()
      if (!hasFocus) return setActiveId(next.id)
      const items = rootRef.current.querySelectorAll<HTMLElement>(`[data-product="${next.id}"]`)
      const item = [...items].find((element) => element.getClientRects().length > 0)
      item?.focus({ preventScroll: true })
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [active, products, setActiveId])

  if (!active) return null
  const position = products.indexOf(active) + 1

  return (
    <section
      ref={rootRef}
      className="bg-[#0f0f11] font-mono text-[12.5px] leading-6 text-[#c4c4cb] max-[22.4rem]:text-[11.25px] sm:text-[14px] lg:text-[12px] xl:text-[14px] [&:lang(he)]:[font-family:ui-monospace,SFMono-Regular,Menlo,Monaco,Consolas,'Noto_Sans_Hebrew',monospace]"
      onPointerEnter={() => (isOver.current = true)}
      onPointerLeave={() => (isOver.current = false)}
    >
      <div className="mx-auto w-full max-w-[84rem] px-4 pt-16 pb-14 sm:px-6 sm:pt-20">
        <h2 className="text-[27px] leading-[1.15] tracking-[-0.055em] text-balance break-keep text-white sm:text-[46px]">
          {copy.headingLineOne} {copy.headingLineTwo}
          <span aria-hidden="true" className="heading-cursor" />
        </h2>
        <p className="mt-5 max-w-[68ch] text-pretty text-[#8d8d96]">{copy.description}</p>

        <ProductChips
          categories={categories}
          getLinkProps={getLinkProps}
          switchOnly
          className="-mx-4 mt-8 px-4 text-white lg:hidden"
        />

        <div dir="ltr" className="mt-8 gap-[2ch] lg:mt-14 lg:flex lg:h-[36rem]">
          <Frame
            title={<T tone="dim">{t('products')}</T>}
            note={`${position} ${t('of')} ${products.length}`}
            className="hidden w-[25ch] shrink-0 lg:block"
          >
            <div className="flex h-full flex-col justify-between py-6">
              {categories.map((category) => (
                <div key={category.id} role="group" aria-label={category.label}>
                  <p className="px-[2.5ch] text-[#7d7d86]">{category.label.toLowerCase()}</p>
                  {category.products.map((product) => (
                    <button
                      key={product.id}
                      type="button"
                      className="block w-full cursor-pointer px-[2.5ch] ps-[4.5ch] text-start text-[#c4c4cb] outline-none data-[active]:bg-[#fd366e] data-[active]:font-semibold data-[active]:text-[#0f0f11]"
                      {...getLinkProps(product)}
                    >
                      {product.title.toLowerCase()}
                    </button>
                  ))}
                </div>
              ))}
            </div>
          </Frame>

          <div className="flex min-w-0 flex-1 flex-col gap-6">
            <div className="relative h-[25.5rem]">
              <ProductPanes products={products} activeId={active.id} Pane={Pane} />
            </div>
            <Frame title={<T tone="dim">{t('about')}</T>} className="flex-1">
              <div className="flex h-full flex-col justify-center gap-x-[4ch] gap-y-3 px-[2.5ch] py-6 lg:flex-row lg:items-center lg:justify-between">
                <p dir="auto" className="min-h-30 max-w-[74ch] sm:min-h-18 text-pretty text-white lg:min-h-0">
                  {active.description}
                </p>
                <MarketingSiteLink
                  href={active.href}
                  className="link-unstyled shrink-0 text-[#fd5c89] underline underline-offset-4 hover:text-white"
                >
                  {t('open')} {active.title.toLowerCase()}
                </MarketingSiteLink>
              </div>
            </Frame>
          </div>
        </div>

        <p dir="ltr" className="mt-6 hidden gap-[3ch] px-[1ch] text-[#8d8d96] lg:flex">
          <Key name="j" label={t('down')} />
          <Key name="k" label={t('up')} />
        </p>
      </div>
    </section>
  )
}

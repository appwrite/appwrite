import { Fragment, useEffect, useRef, type Ref } from 'react'
import { preload } from 'react-dom'
import { motion } from 'motion/react'
import {
  AppWindow,
  Bot,
  LayoutDashboard,
  Lock,
  MessageSquare,
  Play,
  Rocket,
  Smartphone,
  Store,
  Users,
  type LucideIcon,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { APPS, GOALS, type RewindSlide } from '@/lib/rewind/story'
import type {
  RewindAppId,
  RewindChoices,
  RewindData,
  RewindGoalId,
  RewindSlideId,
} from '@/lib/rewind/types'
import { cn } from '@/lib/utils'
import { RewindChoice } from './RewindChoice'

interface RewindStoryProps {
  slide: RewindSlide
  data: RewindData
  choices: RewindChoices
  onChoose: (choices: Partial<RewindChoices>) => void
  onPlay: () => void
  onSkip: () => void
  isPhone: boolean
  isSideways: boolean
  isCalm: boolean
  /** Room for the controls under the words on a phone. */
  phoneBottom: number
  ref?: Ref<HTMLElement>
}

/** Where the words sit on a wide stage, and how much of it they may take. */
const PLACES: Partial<Record<RewindSlideId, string>> = {
  opening: 'top-[64%] max-w-[76%]',
  arrival: 'top-[24%] max-w-[39%]',
  tenure: 'top-[10%] max-w-[37%]',
  steps: 'top-[7%] max-w-[62%]',
  products: 'top-[6.6%] max-w-[72%]',
  agents: 'top-[6.6%] max-w-[66%]',
  days: 'top-[6.6%] max-w-[72%]',
  ships: 'top-[6.6%] max-w-[66%]',
  world: 'top-[19%] max-w-[37%]',
  next: 'top-[6.6%] max-w-[66%]',
  quest: 'top-[8%] max-w-[36%]',
  blueprint: 'top-[6.6%] max-w-[37%]',
}

const GOAL_ICONS: Record<RewindGoalId, LucideIcon> = {
  launch: Rocket,
  users: Users,
  auth: Lock,
  agent: Bot,
}

const APP_ICONS: Record<RewindAppId, LucideIcon> = {
  mobile: Smartphone,
  saas: AppWindow,
  store: Store,
  chat: MessageSquare,
  assistant: Bot,
  internal: LayoutDashboard,
}

const RTL = /[\u0590-\u08ff]/
/** `auto` would go by the first word, which can be an English project name. */
const directionOf = (text: string) => (RTL.test(text) ? 'rtl' : 'ltr')

/** Words rise one after another as the shape behind them settles. */
export function RewindHeadline({
  text,
  isCalm,
  delay,
  className,
}: {
  text: string
  isCalm: boolean
  delay: number
  className?: string
}) {
  // Right-to-left lines would lay out the words of an English name backwards,
  // so those stay together.
  const words = text.split(RTL.test(text) ? / (?![A-Za-z0-9])/ : ' ')
  // Words that arrive later, when the data changes, should not wait their turn.
  const hasEntered = useRef(false)
  useEffect(() => {
    hasEntered.current = true
  }, [])
  return (
    <h1
      dir={directionOf(text)}
      aria-label={text}
      className={cn(
        'font-aeonik-pro text-balance [word-break:auto-phrase] font-medium tracking-[-0.025em] text-[#fafafa]',
        className,
      )}
    >
      {words.map((word, index) => (
        // The words of one headline never reorder.
        <Fragment key={index}>
          <motion.span
            aria-hidden
            className="inline-block"
            initial={isCalm ? { opacity: 0 } : { opacity: 0, y: '0.42em' }}
            animate={{ opacity: 1, y: 0 }}
            transition={{
              duration: 0.7,
              delay: hasEntered.current ? 0 : delay + index * 0.035,
              ease: [0.16, 1, 0.3, 1],
            }}
          >
            {word}
          </motion.span>{' '}
        </Fragment>
      ))}
    </h1>
  )
}

export function RewindStory({
  slide,
  data,
  choices,
  onChoose,
  onPlay,
  onSkip,
  isPhone,
  isSideways,
  isCalm,
  phoneBottom,
  ref,
}: RewindStoryProps) {
  const t = useT()
  const { frameworks } = APPS[choices.app]
  const isPlanning = slide.id === 'blueprint'
  // Every icon loads with the slide, so none is missing right after a pick.
  useEffect(() => {
    if (!isPlanning) return
    for (const app of Object.values(APPS)) {
      app.frameworks?.forEach(({ icon }) => preload(icon, { as: 'image' }))
    }
  }, [isPlanning])
  const isCompact =
    isPhone && (slide.id === 'quest' || slide.id === 'blueprint')
  const start = isCalm ? 0.1 : slide.id === 'opening' ? 0.9 : 0.85
  const reveal = (order: number) => ({
    initial: { opacity: 0 },
    animate: { opacity: 1 },
    transition: { duration: 0.6, delay: start + 0.35 + order * 0.14 },
  })

  return (
    <motion.section
      key={slide.id}
      ref={ref}
      // The scene never mirrors, so the words keep their side of it.
      dir="ltr"
      exit={{ opacity: 0, transition: { duration: 0.28 } }}
      className={cn(
        'pointer-events-none absolute z-20',
        isSideways
          ? 'left-0 flex w-[46%] flex-col overflow-y-auto pl-5 [justify-content:safe_center] md:pl-[7.22%]'
          : isPhone
            ? 'inset-x-0 px-5'
            : ['left-[7.22%]', PLACES[slide.id]],
        // Small phones scroll the choices, clear of the transport.
        isCompact && 'overflow-y-auto overscroll-contain',
      )}
      style={
        !isPhone
          ? undefined
          : isSideways
            ? { top: 28, bottom: slide.id === 'opening' ? 16 : 72 }
            : slide.id === 'opening'
              ? // Right under the numerals, as one title in the middle.
                { top: '54%' }
              : {
                  bottom: phoneBottom,
                  maxHeight: `calc(100% - ${phoneBottom + 160}px)`,
                }
      }
    >
      <RewindHeadline
        text={slide.headline}
        isCalm={isCalm}
        delay={start}
        className={
          isPhone
            ? isCompact || isSideways
              ? 'text-[28px] leading-[32px]'
              : 'text-[36px] leading-[39px] [@media(max-height:740px)]:text-[31px] [@media(max-height:740px)]:leading-[34px]'
            : 'text-[clamp(34px,min(4.17vw,7.1dvh),76px)] leading-[1.034]'
        }
      />
      {slide.line ? (
        <motion.p
          {...reveal(0)}
          dir={directionOf(slide.line)}
          className={cn(
            'max-w-[430px] text-pretty text-[#a8a8b3]',
            isPhone
              ? 'mt-3 text-[15px] leading-[22px]'
              : 'mt-5 text-[17px] leading-[27px]',
          )}
        >
          {slide.line}
        </motion.p>
      ) : null}

      {slide.id === 'opening' ? (
        <motion.div
          {...reveal(0)}
          className="pointer-events-auto mt-6 flex gap-2"
        >
          <Button
            type="button"
            className="gap-2 bg-[#fd366e] text-white hover:bg-[#fd366e]/90"
            onClick={onPlay}
          >
            <Play className="size-3.5 fill-current" aria-hidden />
            {t('Play')}
          </Button>
          <Button type="button" variant="outline" onClick={onSkip}>
            {t('Skip to card')}
          </Button>
        </motion.div>
      ) : null}

      {slide.id === 'quest' ? (
        <motion.div
          {...reveal(1)}
          className={cn(
            'pointer-events-auto',
            isPhone ? 'mt-4' : 'mt-[clamp(24px,9dvh,84px)] w-[504px]',
          )}
        >
          <p
            dir="auto"
            className="text-[14px] font-semibold text-[#fafafa] md:text-[16px]"
          >
            {t("What's first for {project} in 2027?").replace(
              '{project}',
              data.project?.name ?? '',
            )}
          </p>
          <div className="mt-3 grid grid-cols-2 gap-2">
            {GOALS.map((goal) => {
              const Icon = GOAL_ICONS[goal.id]
              const isSelected = choices.goal === goal.id
              return (
                <RewindChoice
                  key={goal.id}
                  isSelected={isSelected}
                  onSelect={() =>
                    onChoose({ goal: isSelected ? null : goal.id })
                  }
                  className="p-3 md:p-4"
                >
                  <Icon
                    className={cn(
                      'size-[18px]',
                      isSelected ? 'text-[#fd366e]' : 'text-[#a8a8b3]',
                    )}
                    aria-hidden
                  />
                  <span className="mt-2 block text-[14px] font-semibold leading-5 text-[#fafafa] md:mt-3">
                    {t(goal.label)}
                  </span>
                  <span className="mt-0.5 block text-[13px] leading-[18px] text-[#a8a8b3] max-md:[@media(max-height:740px)]:hidden">
                    {t(goal.line)}
                  </span>
                </RewindChoice>
              )
            })}
          </div>
        </motion.div>
      ) : null}

      {slide.id === 'blueprint' ? (
        <motion.div
          {...reveal(1)}
          className={cn(
            'pointer-events-auto',
            isPhone ? 'mt-4' : 'mt-[clamp(20px,6.6dvh,60px)] w-[520px]',
          )}
        >
          <div className="grid grid-cols-3 gap-2">
            {(Object.keys(APPS) as RewindAppId[]).map((id) => {
              const Icon = APP_ICONS[id]
              const isSelected = choices.app === id
              return (
                <RewindChoice
                  key={id}
                  isSelected={isSelected}
                  onSelect={() => onChoose({ app: id })}
                  className="p-3 md:p-3.5"
                >
                  <Icon
                    className={cn(
                      'size-[18px]',
                      isSelected ? 'text-[#fd366e]' : 'text-[#a8a8b3]',
                    )}
                    aria-hidden
                  />
                  <span className="mt-2 block text-[13px] font-semibold leading-[18px] text-[#fafafa] md:mt-4 md:text-[14px]">
                    {t(APPS[id].label)}
                  </span>
                </RewindChoice>
              )
            })}
          </div>
          {frameworks ? (
            <motion.div
              key={choices.app}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              transition={{ duration: 0.35 }}
            >
              <p className="mt-4 text-[14px] font-semibold text-[#fafafa] md:mt-6">
                {t('Framework')}
              </p>
              <div className="-mx-5 mt-2 flex gap-2 overflow-x-auto px-5 py-0.5 [scrollbar-width:none] md:mx-0 md:mt-3 md:grid md:grid-cols-4 md:px-0">
                {frameworks.map(({ id, label, icon }) => {
                  const isSelected = choices.framework === id
                  return (
                    <RewindChoice
                      key={id}
                      isSelected={isSelected}
                      onSelect={() =>
                        onChoose({ framework: isSelected ? '' : id })
                      }
                      className="flex h-10 shrink-0 items-center justify-center gap-2 whitespace-nowrap px-3 text-[13px] font-medium text-[#fafafa] md:px-2"
                    >
                      <img
                        src={icon}
                        alt=""
                        className="size-4 object-contain brightness-0 invert"
                      />
                      {label}
                    </RewindChoice>
                  )
                })}
              </div>
            </motion.div>
          ) : null}
        </motion.div>
      ) : null}
    </motion.section>
  )
}

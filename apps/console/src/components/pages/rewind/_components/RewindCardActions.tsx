import { useState } from 'react'
import { motion } from 'motion/react'
import {
  ArrowRight,
  Check,
  Copy,
  Download,
  Eye,
  EyeOff,
  RotateCcw,
  Shirt,
} from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'
import { REWIND_EVENTS, type RewindTrack } from '@/lib/rewind/analytics'
import {
  MAX_CARD_STAMPS,
  type RewindCard,
  type RewindStamp,
} from '@/lib/rewind/card'
import type { StageRect } from '@/lib/rewind/scene/engine'
import type {
  RewindChoices,
  RewindFormatId,
  RewindShowId,
  RewindStampId,
} from '@/lib/rewind/types'
import { cn } from '@/lib/utils'
import { RewindHeadline } from './RewindStory'
import { RewindShareMenu } from './RewindShareMenu'
import { RewindStampBadge } from './RewindStampBadge'

interface RewindCardActionsProps {
  headline: string
  earned: RewindStamp[]
  picked: RewindStampId[]
  choices: RewindChoices
  hasProject: boolean
  onChoose: (choices: Partial<RewindChoices>) => void
  renderImage: () => Promise<Blob>
  /** The wide card people see when the link is posted. */
  sharedCard: RewindCard
  renderSharedCard: () => Promise<Blob>
  onReplay: () => void
  onTrack: RewindTrack
  /** The no-project story ends on starting one. */
  onCreateProject: (() => void) | null
  /** Opens the part of the project their pick for 2027 starts in. */
  goal: { label: string; onOpen: () => void } | null
  isPhone: boolean
  isSideways: boolean
  isCalm: boolean
  /** Part of the card is still loading, so it cannot be kept yet. */
  isLoading: boolean
  card: StageRect
}

const FILE_NAME = 'appwrite-rewind-2026.png'

const FORMATS: { id: RewindFormatId; label: string; shape: string }[] = [
  { id: 'card', label: 'Card', shape: 'h-3.5 w-[11px]' },
  { id: 'story', label: 'Story', shape: 'h-4 w-[9px]' },
  { id: 'landscape', label: 'Landscape', shape: 'h-[9px] w-4' },
]

const SHOWN: { id: RewindShowId; label: string }[] = [
  { id: 'name', label: 'Name' },
  { id: 'project', label: 'Project' },
  { id: 'numbers', label: 'Numbers' },
  { id: 'stack', label: 'Products' },
  { id: 'stamps', label: 'Stamps' },
]

const canShareFiles = () =>
  typeof navigator.canShare === 'function' &&
  navigator.canShare({
    files: [new File([''], FILE_NAME, { type: 'image/png' })],
  })

export function RewindCardActions({
  headline,
  earned,
  picked,
  choices,
  hasProject,
  onChoose,
  renderImage,
  sharedCard,
  renderSharedCard,
  onReplay,
  onTrack,
  onCreateProject,
  goal,
  isPhone,
  isSideways,
  isCalm,
  isLoading,
  card,
}: RewindCardActionsProps) {
  const t = useT()
  const [isBusy, setIsBusy] = useState(false)
  const [canShare] = useState(canShareFiles)

  const run = async (
    target: 'download' | 'copy' | 'image',
    action: () => Promise<string | null>,
  ) => {
    if (isBusy) return
    setIsBusy(true)
    try {
      const message = await action()
      onTrack(REWIND_EVENTS.shared, { target, format: choices.format })
      if (message) toast.success(message)
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return
      toast.error(t("Couldn't create the card image. Try again."))
    } finally {
      setIsBusy(false)
    }
  }

  const download = () =>
    run('download', async () => {
      const url = URL.createObjectURL(await renderImage())
      const link = document.createElement('a')
      link.href = url
      link.download = FILE_NAME
      link.click()
      window.setTimeout(() => URL.revokeObjectURL(url), 10_000)
      return t('Card image downloaded.')
    })
  const copy = () =>
    run('copy', async () => {
      // Safari only allows this when the promise is handed over in the click.
      await navigator.clipboard.write([
        new ClipboardItem({ 'image/png': renderImage() }),
      ])
      return t('Card image copied.')
    })
  const share = () =>
    run('image', async () => {
      const file = new File([await renderImage()], FILE_NAME, {
        type: 'image/png',
      })
      await navigator.share({
        files: [file],
        text: t("Here's my 2026 on Appwrite."),
      })
      return null
    })

  const toggle = (id: RewindStampId) => {
    // The newest pick replaces the oldest once the card is full.
    const stamps = picked.includes(id)
      ? picked.filter((entry) => entry !== id)
      : [...picked, id].slice(-MAX_CARD_STAMPS)
    onChoose({ stamps })
  }

  const count = earned.length
  const line =
    count === 0
      ? null
      : count === 1
        ? t("You earned 1 stamp this year. It's ready to go on your card.")
        : count <= MAX_CARD_STAMPS
          ? t(
              'You earned {count} stamps this year. All of them fit on your card.',
            ).replace('{count}', String(count))
          : t(
              'You earned {count} stamps this year. Pick up to 4 for your card.',
            ).replace('{count}', String(count))
  const canPick = count > 0 && choices.show.stamps
  const shown = SHOWN.filter(({ id }) =>
    id === 'project' ? hasProject : id === 'stamps' ? count > 0 : true,
  )
  const start = isCalm ? 0 : 1
  const reveal = (order: number) => ({
    initial: { opacity: 0 },
    animate: { opacity: 1 },
    transition: { duration: 0.6, delay: start + 0.3 + order * 0.14 },
  })

  return (
    <motion.section
      exit={{ opacity: 0, transition: { duration: 0.28 } }}
      className={cn(
        'absolute z-20 flex flex-col',
        isSideways
          ? 'bottom-0 left-[50%] right-4 top-6 gap-2.5 overflow-y-auto pb-3 [justify-content:safe_center]'
          : isPhone
            ? 'inset-x-4 bottom-4 justify-end gap-2.5'
            : 'inset-y-0 left-[53.9%] right-[7.22%] max-w-[560px] justify-center gap-[clamp(14px,2.6dvh,28px)]',
      )}
      style={
        isPhone && !isSideways ? { top: card.y + card.height + 16 } : undefined
      }
    >
      <div>
        {isPhone ? (
          <h1 className="sr-only">{headline}</h1>
        ) : (
          <RewindHeadline
            text={headline}
            isCalm={isCalm}
            delay={start}
            className="text-[clamp(30px,min(3.6vw,6.2dvh),60px)] leading-[1.08]"
          />
        )}
        {line && !isPhone ? (
          <motion.p
            {...reveal(0)}
            dir="auto"
            className="mt-4 text-pretty text-[17px] leading-[27px] text-[#a8a8b3]"
          >
            {line}
          </motion.p>
        ) : null}
      </div>

      <motion.div
        {...reveal(1)}
        className={cn('flex flex-col', isPhone ? 'gap-2' : 'gap-3')}
      >
        <div
          role="group"
          aria-label={t('Format')}
          className="flex rounded-[10px] bg-[#232327] p-1"
        >
          {FORMATS.map((format) => {
            const isSelected = choices.format === format.id
            return (
              <button
                key={format.id}
                type="button"
                aria-pressed={isSelected}
                onClick={() => onChoose({ format: format.id })}
                className={cn(
                  'flex h-8 min-w-0 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-[7px] text-[12px] font-medium md:gap-2 md:text-[13px] transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  isSelected
                    ? 'bg-[#3a3a41] text-[#fafafa]'
                    : 'text-[#a8a8b3] hover:text-[#fafafa]',
                )}
              >
                <span
                  className={cn(
                    'shrink-0 rounded-[2.5px] border-[1.5px] border-current',
                    format.shape,
                  )}
                  aria-hidden
                />
                {t(format.label)}
              </button>
            )
          })}
        </div>
        <div
          role="group"
          aria-label={t('Show on image')}
          className={cn(
            'flex items-center gap-1.5',
            isPhone
              ? '[scrollbar-width:none] -mx-4 overflow-x-auto px-4'
              : 'flex-wrap',
          )}
        >
          {shown.map(({ id, label }) => {
            const isShown = choices.show[id]
            return (
              <button
                key={id}
                type="button"
                aria-pressed={isShown}
                onClick={() =>
                  onChoose({ show: { ...choices.show, [id]: !isShown } })
                }
                className={cn(
                  'flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border px-3 text-[13px] transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  isShown
                    ? 'border-[#56565f] bg-[#1d1d21] text-[#fafafa]'
                    : 'border-[#2d2d31] text-[#8b8b96] hover:border-[#45454d]',
                )}
              >
                {isShown ? (
                  <Eye className="size-3.5" aria-hidden />
                ) : (
                  <EyeOff className="size-3.5" aria-hidden />
                )}
                {t(label)}
              </button>
            )
          })}
        </div>
      </motion.div>

      {canPick ? (
        <motion.div
          {...reveal(2)}
          role="group"
          aria-label={t('Stamps')}
          className={
            isPhone
              ? '[scrollbar-width:none] -mx-4 flex gap-2 overflow-x-auto px-4'
              : 'grid max-h-[30dvh] gap-2 lg:grid-cols-2 overflow-y-auto'
          }
        >
          {earned.map((stamp) => {
            const isPicked = picked.includes(stamp.id)
            return (
              <button
                key={stamp.id}
                type="button"
                aria-pressed={isPicked}
                aria-label={isPhone ? stamp.name : undefined}
                onClick={() => toggle(stamp.id)}
                className={cn(
                  'flex shrink-0 cursor-pointer items-center gap-3 rounded-[10px] border text-start transition-colors duration-200 outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  isPhone ? 'p-1.5' : 'p-3',
                  isPicked
                    ? 'border-[#56565f] bg-[#1d1d21]'
                    : 'border-[#2d2d31] hover:border-[#45454d]',
                )}
              >
                <RewindStampBadge
                  id={stamp.id}
                  isPicked={isPicked}
                  className="size-10 shrink-0 md:size-11"
                />
                {isPhone ? null : (
                  <>
                    <span className="min-w-0 flex-1">
                      <span className="block text-[14px] font-semibold leading-5 text-[#fafafa]">
                        {stamp.name}
                      </span>
                      <span className="block text-[13px] leading-[18px] text-[#a8a8b3]">
                        {stamp.description}
                      </span>
                    </span>
                    <Check
                      className={cn(
                        'size-4 shrink-0 text-[#fafafa] transition-opacity',
                        !isPicked && 'opacity-0',
                      )}
                      aria-hidden
                    />
                  </>
                )}
              </button>
            )
          })}
        </motion.div>
      ) : null}

      <motion.div
        {...reveal(3)}
        className="grid grid-cols-6 gap-2 md:flex md:flex-wrap"
      >
        {/* Sits on the Share button and points at it. */}
        <motion.p
          initial={isCalm ? { opacity: 0 } : { opacity: 0, y: 10, scale: 0.9 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          transition={
            isCalm
              ? { duration: 0.3 }
              : {
                  type: 'spring',
                  stiffness: 340,
                  damping: 20,
                  delay: start + 1.5,
                }
          }
          className="relative col-span-6 mb-1 flex h-8 w-fit origin-bottom whitespace-nowrap items-center gap-2 justify-self-center rounded-lg bg-[#2d2d31] px-3 text-[13px] font-medium text-[#fafafa] max-[339px]:gap-1.5 max-[339px]:px-2 max-[339px]:text-[12px] md:max-lg:gap-1.5 md:max-lg:px-2 md:max-lg:text-[12px] md:origin-bottom-left md:basis-auto rtl:md:origin-bottom-right"
        >
          <Shirt className="size-4 shrink-0 text-[#fd366e]" aria-hidden />
          {t('Post your card for a shot at Appwrite merch.')}
          <span
            className="absolute -bottom-1 start-1/2 size-2.5 -translate-x-1/2 rotate-45 rounded-[2px] bg-[#2d2d31] md:start-9"
            aria-hidden
          />
        </motion.p>
        <span className="hidden basis-full md:block" aria-hidden />
        <RewindShareMenu
          card={sharedCard}
          renderCard={renderSharedCard}
          onShareImage={canShare ? () => void share() : null}
          onTrack={onTrack}
          isLoading={isLoading}
          className="col-span-6 h-11 gap-2 bg-[#fd366e] text-white hover:bg-[#fd366e]/90 md:h-9"
        />
        <Button
          type="button"
          variant="outline"
          className="col-span-2 h-11 gap-2 md:h-9"
          disabled={isBusy || isLoading}
          onClick={() => void download()}
        >
          <Download className="size-4" aria-hidden />
          {t('Download')}
        </Button>
        <Button
          type="button"
          variant="outline"
          className="col-span-2 h-11 gap-2 md:h-9"
          disabled={isBusy || isLoading}
          onClick={() => void copy()}
        >
          <Copy className="size-4" aria-hidden />
          {t('Copy')}
        </Button>
        <Button
          type="button"
          variant="outline"
          className="col-span-2 h-11 gap-2 md:h-9"
          onClick={onReplay}
        >
          <RotateCcw className="size-4" aria-hidden />
          {t('Replay')}
        </Button>
        {goal ? (
          <Button
            type="button"
            variant="outline"
            className="col-span-6 h-11 gap-2 md:h-9"
            onClick={goal.onOpen}
          >
            {goal.label}
            <ArrowRight className="size-4 rtl:rotate-180" aria-hidden />
          </Button>
        ) : null}
        {onCreateProject ? (
          <Button
            type="button"
            variant="outline"
            className="col-span-6 h-11 md:h-9"
            onClick={onCreateProject}
          >
            {t('Create project')}
          </Button>
        ) : null}
      </motion.div>
    </motion.section>
  )
}

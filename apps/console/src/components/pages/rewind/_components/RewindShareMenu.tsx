import { useState, type ReactNode } from 'react'
import { ImageUp, Link2, Loader2, Share2, Shirt } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { LinkedInBrandIcon } from '@/lib/community/LinkedInBrandIcon'
import { XBrandIcon } from '@/lib/community/XBrandIcon'
import { useT } from '@/lib/i18n/translate'
import { REWIND_EVENTS, type RewindTrack } from '@/lib/rewind/analytics'
import type { RewindCard } from '@/lib/rewind/card'
import {
  createShareUrl,
  getPostUrl,
  type RewindNetwork,
} from '@/lib/rewind/share'

interface RewindShareMenuProps {
  /** The wide card, the shape social networks show a link in. */
  card: RewindCard
  renderCard: () => Promise<Blob>
  /** Hands the image itself to other apps, on devices that can. */
  onShareImage: (() => void) | null
  onTrack: RewindTrack
  /** Part of the card is still loading. */
  isLoading: boolean
  className?: string
}

type Target = RewindNetwork | 'link'

export function RewindShareMenu({
  card,
  renderCard,
  onShareImage,
  onTrack,
  isLoading,
  className,
}: RewindShareMenuProps) {
  const t = useT()
  const [isOpen, setIsOpen] = useState(false)
  const [preview, setPreview] = useState<string | null>(null)
  const [pending, setPending] = useState<Target | null>(null)

  const toggle = (next: boolean) => {
    setIsOpen(next)
    if (!next) return
    setPreview(null)
    renderCard()
      .then((image) => {
        const reader = new FileReader()
        reader.onload = () => setPreview(String(reader.result))
        reader.readAsDataURL(image)
      })
      // The links below still work, and say so themselves if they fail.
      .catch(() => {})
  }

  const run = async (target: Target, action: () => Promise<void>) => {
    if (pending) return
    setPending(target)
    try {
      await action()
      onTrack(REWIND_EVENTS.shared, { target, format: card.format })
      setIsOpen(false)
    } catch {
      toast.error(t("Couldn't create your share link. Try again."))
    } finally {
      setPending(null)
    }
  }

  const post = (network: RewindNetwork) =>
    run(network, async () => {
      // Browsers only allow a new tab during the click, before the upload.
      const tab = window.open('', '_blank')
      try {
        if (tab) {
          tab.opener = null
          tab.document.title = t('Creating share link...')
          tab.document.body.style.background = '#19191c'
        }
        const href = getPostUrl(network, {
          url: await createShareUrl(card, renderCard),
          text: t('I just got my Appwrite Rewind 2026!'),
        })
        if (tab) tab.location.replace(href)
        else window.open(href, '_blank', 'noopener')
      } catch (error) {
        tab?.close()
        throw error
      }
    })

  const copyLink = () =>
    run('link', async () => {
      // Safari only allows this when the promise is handed over in the click.
      const link = createShareUrl(card, renderCard).then(
        (url) => new Blob([url], { type: 'text/plain' }),
      )
      await navigator.clipboard.write([
        new ClipboardItem({ 'text/plain': link }),
      ])
      toast.success(t('Share link copied'))
    })

  const item = (
    target: Target | 'image',
    icon: ReactNode,
    label: string,
    onClick: () => void,
  ) => (
    <button
      type="button"
      disabled={pending !== null}
      onClick={onClick}
      className="flex h-10 w-full cursor-pointer items-center gap-3 rounded-md px-3 text-start text-[14px] text-[#fafafa] transition-colors outline-none hover:bg-[#2d2d31] focus-visible:bg-[#2d2d31] disabled:cursor-default disabled:opacity-60"
    >
      <span className="flex size-4 shrink-0 items-center justify-center text-[#a8a8b3]">
        {pending === target ? (
          <Loader2 className="size-4 animate-spin" aria-hidden />
        ) : (
          icon
        )}
      </span>
      {pending === target ? t('Creating share link...') : label}
    </button>
  )

  return (
    <Popover open={isOpen} onOpenChange={toggle}>
      <PopoverTrigger asChild>
        <Button type="button" className={className} disabled={isLoading}>
          {isLoading ? (
            <Loader2 className="size-4 animate-spin" aria-hidden />
          ) : (
            <Share2 className="size-4" aria-hidden />
          )}
          {t('Share')}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        side="top"
        sideOffset={8}
        data-analytics-track="false"
        className="dark w-[320px] rounded-xl border-[#2d2d31] bg-[#1d1d21] p-1.5"
      >
        <div className="mb-1.5 aspect-video overflow-hidden rounded-lg bg-[#232327]">
          {preview ? (
            <img
              src={preview}
              alt=""
              className="size-full animate-in fade-in-0 duration-300"
            />
          ) : null}
        </div>
        <p className="mb-1 flex gap-2 px-3 py-1.5 text-[13px] leading-[18px] text-[#fafafa]">
          <Shirt className="mt-px size-4 shrink-0 text-[#fd366e]" aria-hidden />
          {t(
            'Some people who post their card on X or LinkedIn will get Appwrite merch.',
          )}
        </p>
        {item(
          'x',
          <XBrandIcon className="size-4" />,
          t('Share on X'),
          () => void post('x'),
        )}
        {item(
          'linkedin',
          <LinkedInBrandIcon className="size-4" />,
          t('Share on LinkedIn'),
          () => void post('linkedin'),
        )}
        {item(
          'link',
          <Link2 className="size-4" />,
          t('Copy link'),
          () => void copyLink(),
        )}
        {onShareImage
          ? item(
              'image',
              <ImageUp className="size-4" />,
              t('Share card image'),
              onShareImage,
            )
          : null}
        <p className="px-3 pb-1.5 pt-2 text-[12px] leading-4 text-[#8b8b96]">
          {t('Anyone with the link can see your Rewind card.')}
        </p>
      </PopoverContent>
    </Popover>
  )
}

import { useEffect, useState, type FormEvent } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import type { Flag } from '@appwrite.io/console'
import { ArrowRight, Globe, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  useVisitorCountryCode,
  useVisitorCountryResolutionComplete,
} from '@/hooks/use-visitor-country'
import { useT } from '@/lib/i18n/translate'
import { sdk } from '@/lib/appwrite/sdk'
import { suggestProjectRegion } from '@/lib/project-region-suggestion'
import { PROJECT_NAME_MAX_LENGTH, useRegions } from '@/lib/react-query/hooks'
import { useLocale } from '@/lib/react-query/hooks/locale'
import type { RewindSlide } from '@/lib/rewind/story'
import type { StageRect } from '@/lib/rewind/scene/engine'
import { getUserTimeZone } from '@/lib/timezones'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { RewindHeadline } from './RewindStory'

export interface RewindNewProject {
  name: string
  region?: string
}

interface RewindStartProps {
  slide: RewindSlide
  /** The card was there already, so the words need not wait for it. */
  isSettled: boolean
  /** The project exists, and the card has moved up. */
  isDone: boolean
  onCreate: (project: RewindNewProject) => Promise<void>
  onContinue: () => void
  isPhone: boolean
  isSideways: boolean
  isCalm: boolean
  card: StageRect
}

function RegionFlag({ code }: { code?: string }) {
  const [hasFailed, setHasFailed] = useState(false)
  if (!code || hasFailed) {
    return <Globe className="size-4 text-muted-foreground" aria-hidden />
  }
  return (
    <img
      src={sdk.forConsole.avatars.getFlag({
        code: code.toLowerCase() as Flag,
        width: 80,
        height: 80,
        quality: 100,
      })}
      alt=""
      className="size-4 shrink-0 rounded border border-border/50 object-cover"
      onError={() => setHasFailed(true)}
    />
  )
}

/** Creates a project without leaving the story, next to the card it upgrades. */
export function RewindStart({
  slide,
  isSettled,
  isDone,
  onCreate,
  onContinue,
  isPhone,
  isSideways,
  isCalm,
  card,
}: RewindStartProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const [name, setName] = useState(() => t('My first project'))
  const [region, setRegion] = useState<string | null>(null)
  const [isBusy, setIsBusy] = useState(false)

  const { regions } = useRegions(features.multiRegion && !isDone)
  const open = regions.filter((entry) => !entry.disabled)
  const openIds = open.map((entry) => entry.$id).join()
  const country = useVisitorCountryCode()
  const isLocated = useVisitorCountryResolutionComplete()
  const { data: locale } = useLocale()
  const continent = locale?.continentCode
  useEffect(() => {
    if (region || !openIds || (!country && !isLocated)) return
    setRegion(
      suggestProjectRegion({
        countryCode: country,
        continentCode: continent,
        timeZone: getUserTimeZone(),
        availableRegionIds: openIds.split(','),
      }) ?? null,
    )
  }, [region, openIds, country, isLocated, continent])

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (isBusy) return
    if (!name.trim()) {
      toast.error(t('Name is required'))
      return
    }
    if (open.length > 0 && !region) {
      toast.error(t('Please select a region'))
      return
    }
    setIsBusy(true)
    try {
      await onCreate({ name: name.trim(), region: region ?? undefined })
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to create project')))
    } finally {
      setIsBusy(false)
    }
  }

  // On arrival the last scene flies through here first.
  const [arrival] = useState(isSettled ? 0.25 : 1.15)
  const start = isCalm ? 0 : isDone ? 0.5 : arrival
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
            ? 'inset-x-4 bottom-4 justify-end'
            : 'inset-y-0 left-[53.9%] right-[7.22%] max-w-[520px] justify-center',
      )}
      style={
        isPhone && !isSideways ? { top: card.y + card.height + 16 } : undefined
      }
    >
      <AnimatePresence mode="wait">
        <motion.div
          key={isDone ? 'done' : 'form'}
          exit={{ opacity: 0, transition: { duration: 0.2 } }}
        >
          <RewindHeadline
            text={slide.headline}
            isCalm={isCalm}
            delay={start}
            className={
              isPhone
                ? 'text-[26px] leading-[29px]'
                : 'text-[clamp(30px,min(3.6vw,6.2dvh),60px)] leading-[1.08]'
            }
          />
          {slide.line ? (
            <motion.p
              {...reveal(0)}
              dir="auto"
              className="mt-2 text-pretty text-[14px] leading-5 text-[#a8a8b3] md:mt-4 md:text-[17px] md:leading-[27px]"
            >
              {slide.line}
            </motion.p>
          ) : null}
          {isDone ? (
            <motion.div {...reveal(1)} className="mt-5 md:mt-8">
              <Button
                type="button"
                className="h-11 w-full gap-2 bg-[#fd366e] text-white hover:bg-[#fd366e]/90 md:w-auto md:px-6"
                onClick={onContinue}
              >
                {t('Share your card')}
                <ArrowRight className="size-4 rtl:rotate-180" aria-hidden />
              </Button>
            </motion.div>
          ) : (
            <motion.form
              {...reveal(1)}
              className="mt-4 grid grid-cols-2 gap-3 md:mt-8 md:gap-4"
              onSubmit={(event) => void submit(event)}
            >
              <div
                className={cn(
                  'space-y-1.5 md:space-y-2',
                  open.length > 0 ? 'col-span-1' : 'col-span-2',
                )}
              >
                <Label htmlFor="rewind-project">{t('Project name')}</Label>
                <Input
                  id="rewind-project"
                  value={name}
                  maxLength={PROJECT_NAME_MAX_LENGTH}
                  disabled={isBusy}
                  autoComplete="off"
                  // Anything smaller makes phones zoom in.
                  className="h-11 text-[16px] md:text-[14px]"
                  onFocus={(event) => event.currentTarget.select()}
                  onChange={(event) => setName(event.target.value)}
                />
              </div>
              {open.length > 0 ? (
                <div className="space-y-1.5 md:space-y-2">
                  <Label htmlFor="rewind-region">{t('Region')}</Label>
                  <Select
                    value={region ?? undefined}
                    onValueChange={setRegion}
                    disabled={isBusy}
                  >
                    <SelectTrigger
                      id="rewind-region"
                      className="h-11 w-full text-[14px] data-[size=default]:h-11"
                    >
                      <SelectValue placeholder={t('Select a region')} />
                    </SelectTrigger>
                    <SelectContent>
                      {open.map((entry) => (
                        <SelectItem key={entry.$id} value={entry.$id}>
                          <RegionFlag code={entry.flag} />
                          {entry.name || entry.$id}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              ) : null}
              <div className="col-span-2 flex items-center gap-2 md:mt-2">
                <Button
                  type="submit"
                  className="h-11 flex-1 gap-2 bg-[#fd366e] text-[15px] text-white hover:bg-[#fd366e]/90"
                  disabled={isBusy}
                >
                  {isBusy ? (
                    <Loader2 className="size-4 animate-spin" aria-hidden />
                  ) : null}
                  {t('Create project')}
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  className="h-11 text-[#a8a8b3]"
                  disabled={isBusy}
                  onClick={onContinue}
                >
                  {t('Skip for now')}
                </Button>
              </div>
            </motion.form>
          )}
        </motion.div>
      </AnimatePresence>
    </motion.section>
  )
}

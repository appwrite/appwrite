import { ChevronRight } from 'lucide-react'
import { SpriteIcon } from '@/components/ui/sprite-icon'
import { useI18n } from '@/lib/i18n'
import { HOME_HERO_DARK_SRC, HOME_HERO_LIGHT_SRC } from './head'

/** The Console in a window frame, cut off by the bottom edge of the hero. */
export function HeroConsoleFrame() {
  const { catalog } = useI18n()
  const homeCopy = catalog.website.home

  return (
    <div className="relative z-[1] mt-8 w-full sm:mt-10">
      <div className="mx-auto w-full max-w-full px-3 sm:max-w-[min(100vw-3rem,84rem)] sm:px-6 lg:max-w-[min(100vw-4rem,88rem)]">
        <div className="relative isolate z-[1] flex w-full flex-col overflow-hidden rounded-t-[20px] border-x-2 border-t-2 border-b-0 border-muted-foreground/8 bg-muted-foreground/[0.035] px-1.5 pb-0 pt-1 sm:rounded-t-[28px] sm:px-4 dark:border-muted/30 dark:bg-muted/10">
          <div className="relative z-10 flex h-8 shrink-0 items-center gap-2 text-start sm:h-10">
            <div
              className="ms-1.5 flex items-center gap-1.5 sm:ms-2"
              aria-hidden
            >
              <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
              <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
              <span className="size-2 rounded-full bg-muted-foreground/30 sm:size-2.5" />
            </div>
            <div className="ms-1.5 flex min-w-0 items-center gap-1.5 pe-2 text-[11px] text-muted-foreground sm:ms-2 sm:pe-4 sm:text-[12px]">
              <span className="font-medium text-foreground">
                {homeCopy.heroPreviewWorkspace}
              </span>
              <SpriteIcon icon={ChevronRight} className="size-3" />
              <span className="truncate">
                {homeCopy.heroPreviewOrganization}
              </span>
              <SpriteIcon icon={ChevronRight} className="size-3" />
              <span className="truncate">{homeCopy.heroPreviewProject}</span>
            </div>
          </div>
          <div className="relative z-10 aspect-[148/65] w-full overflow-hidden">
            <img
              src={HOME_HERO_LIGHT_SRC}
              alt={homeCopy.heroImageAlt}
              width={1920}
              height={1234}
              fetchPriority="high"
              decoding="async"
              className="block h-full w-full rounded-t-md object-cover object-top opacity-95 dark:hidden sm:rounded-t-lg"
            />
            <img
              src={HOME_HERO_DARK_SRC}
              alt={homeCopy.heroImageAlt}
              width={1920}
              height={1234}
              fetchPriority="high"
              decoding="async"
              className="hidden h-full w-full rounded-t-md object-cover object-top opacity-95 dark:block sm:rounded-t-lg"
            />
          </div>
        </div>
      </div>
    </div>
  )
}

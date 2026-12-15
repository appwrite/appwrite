import { Link } from '@tanstack/react-router'
import { ArrowUpCircle, Plus, type LucideIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { RESOURCE_CARD_BASE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** Organizations with fewer projects than this get the card in their project grid. */
export const NEW_PROJECT_CARD_MAX_PROJECTS = 6

/** Same shell as a project card, drawn as an empty dashed slot. */
const SLOT_CLASSNAME = cn(
  RESOURCE_CARD_BASE_CLASSNAME,
  'flex flex-col items-center justify-center border-dashed border-muted-foreground/30 bg-transparent px-6 py-4 text-center',
)

function SlotIcon({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-border bg-card text-muted-foreground transition-colors group-hover:text-foreground">
      <Icon className="h-5 w-5" />
    </span>
  )
}

type NewProjectCardProps = {
  orgId: string
  /** Projects the plan allows; `null` or `0` when it sets no limit. */
  limit: number | null
  /** Active projects in the organization. */
  used: number
  onCreate: () => void
}

/**
 * Project-sized card at the end of the project grid: creates a project, or,
 * once the plan's project limit is reached, offers an upgrade instead.
 */
export function NewProjectCard({
  orgId,
  limit,
  used,
  onCreate,
}: NewProjectCardProps) {
  const t = useT()
  const atLimit = limit !== null && limit > 0 && used >= limit

  if (atLimit) {
    return (
      <div className={SLOT_CLASSNAME} data-new-project-card="upgrade">
        <SlotIcon icon={ArrowUpCircle} />
        <h3 className="mt-3 text-[14px] font-medium text-foreground">
          {t('Need more projects?')}
        </h3>
        <p className="mt-0.5 max-w-80 text-[12px] text-muted-foreground">
          {t("You've used all the projects your plan includes.")}
        </p>
        <Button
          asChild
          variant="brandCta"
          size="sm"
          className="mt-3 h-8 px-3 text-[12px] font-medium"
        >
          <Link
            to="/upgrade"
            search={{ orgId }}
            {...analyticsAttrs('new-project-card-upgrade')}
          >
            {t('Upgrade plan')}
          </Link>
        </Button>
      </div>
    )
  }

  return (
    <button
      type="button"
      onClick={onCreate}
      className={cn(
        SLOT_CLASSNAME,
        'cursor-pointer hover:border-muted-foreground/50 hover:bg-card/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
      )}
      data-new-project-card="create"
      {...analyticsAttrs('new-project-card-create')}
    >
      <SlotIcon icon={Plus} />
      <span className="mt-3 text-[14px] font-medium text-foreground">
        {t('Create project')}
      </span>
      <span className="mt-0.5 max-w-80 text-[12px] text-muted-foreground">
        {t('Start another app or a separate environment.')}
      </span>
    </button>
  )
}

import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import {
  SpecificationSliders,
  type SliderSpecification,
} from '@/components/global/shared/SpecificationSliders'
import { useT } from '@/lib/i18n/translate'

type SpecificationCardProps = {
  title: string
  description: string
  specs: SliderSpecification[]
  selectedSlug: string
  onSelectedSlugChange: (slug: string) => void
  hasChanges: boolean
  isSaving: boolean
  onSave: () => void
  footerNote?: ReactNode
}

export function SpecificationCard({
  title,
  description,
  specs,
  selectedSlug,
  onSelectedSlugChange,
  hasChanges,
  isSaving,
  onSave,
  footerNote,
}: SpecificationCardProps) {
  const t = useT()

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">{title}</h3>
        <p className="text-[13px] text-muted-foreground mt-1">{description}</p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-5 max-w-xl">
        <SpecificationSliders
          name={title}
          specifications={specs}
          value={selectedSlug}
          onChange={onSelectedSlugChange}
        />
      </div>
      {footerNote ? (
        <div className="border-t border-border px-6 py-3">{footerNote}</div>
      ) : null}
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={!hasChanges || isSaving}
          onClick={onSave}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}

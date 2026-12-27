import { useSyncStateFromServer } from '@/hooks/use-sync-state-from-server'
import { Button } from '@/components/ui/button'
import { isSameList } from '@/lib/ai/guardrails'
import { useT } from '@/lib/i18n/translate'
import { GuardrailsPicker } from './GuardrailsPicker'

interface GuardrailsCardProps {
  projectId: string
  /** What the guardrails check, already translated. */
  description: string
  /** The saved guardrails of the function or site. */
  guardrailIds: string[]
  onSave: (guardrailIds: string[]) => void
  /** A save of the function or site is running. */
  disabled: boolean
}

/** Settings card for the guardrails of a function or a site. */
export function GuardrailsCard({
  projectId,
  description,
  guardrailIds,
  onSave,
  disabled,
}: GuardrailsCardProps) {
  const t = useT()
  const [draft, setDraft] = useSyncStateFromServer(guardrailIds)

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Guardrails')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">{description}</p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <GuardrailsPicker
          projectId={projectId}
          value={draft}
          onChange={setDraft}
          disabled={disabled}
        />
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={isSameList(draft, guardrailIds) || disabled}
          onClick={() => onSave(draft)}
        >
          {t('Update')}
        </Button>
      </div>
    </div>
  )
}

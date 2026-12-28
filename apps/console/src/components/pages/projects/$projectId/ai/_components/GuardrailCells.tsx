import type { Models } from '@appwrite.io/console'
import { ShieldCheck } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import {
  AI_GUARDRAIL_ACTIONS,
  AI_GUARDRAIL_TARGETS,
  getAIGuardrailType,
} from '@/lib/ai/guardrails'
import { useT, type Translator } from '@/lib/i18n/translate'

/** What a guardrail looks for, as its icon and name. */
export function GuardrailType({ type }: { type: Models.AiGuardrail['type'] }) {
  const t = useT()
  const info = getAIGuardrailType(type)
  // A type the Console doesn't know yet still gets a row.
  const Icon = info?.icon ?? ShieldCheck
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap text-[13px] text-foreground">
      <Icon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
      {t(info?.label ?? type)}
    </span>
  )
}

export function GuardrailActionBadge({
  action,
}: {
  action: Models.AiGuardrail['action']
}) {
  const t = useT()
  const info = AI_GUARDRAIL_ACTIONS.find((item) => item.id === action)
  return (
    <Badge variant={info?.badge ?? 'outline'} className="shrink-0 text-[10px]">
      {t(info?.label ?? action)}
    </Badge>
  )
}

/** Where a guardrail looks: `Input`, `Output` or `Input and output`. */
export function getGuardrailTargetsLabel(
  targets: Models.AiGuardrail['targets'],
  t: Translator,
): string {
  if (targets.length === AI_GUARDRAIL_TARGETS.length) {
    return t('Input and output')
  }
  return AI_GUARDRAIL_TARGETS.filter((target) => targets.includes(target.id))
    .map((target) => t(target.label))
    .join(', ')
}

import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import type { AIGenerationType } from '@/lib/ai/generations'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { DisabledTooltip } from './DisabledTooltip'

/**
 * What the create generation drawer opens with on this link: a model, as
 * `<providerId>/<model>`, with the type of generation to make with it (text
 * unless set), or a provider to pick a text model of.
 */
export type CreateGenerationPrefill =
  | { model: string; type?: AIGenerationType }
  | { provider: string }

export function getCreateGenerationSearch(prefill: CreateGenerationPrefill) {
  if ('model' in prefill) {
    return { create: prefill.type ?? 'text', model: prefill.model }
  }
  return { create: 'text' as const, provider: prefill.provider }
}

interface CreateGenerationButtonProps {
  projectId: string
  prefill: CreateGenerationPrefill
  /** Why a generation can't be created from here. Disables the button. */
  disabledTooltip?: string
  variant?: 'default' | 'outline'
  /** Off for a primary button, which carries no icon. */
  showIcon?: boolean
  className?: string
}

/**
 * Link from a provider's page to the create generation drawer of the
 * Generations tab, prefilled with the provider or one of its models.
 */
export function CreateGenerationButton({
  projectId,
  prefill,
  disabledTooltip,
  variant = 'outline',
  showIcon = true,
  className,
}: CreateGenerationButtonProps) {
  const t = useT()
  const buttonClassName = cn('h-8 text-[13px]', className)
  const content = (
    <>
      {showIcon ? <AI_PRODUCT_ICON className="me-1.5 h-3.5 w-3.5" /> : null}
      {t('Create generation')}
    </>
  )

  if (disabledTooltip) {
    return (
      <DisabledTooltip tooltip={disabledTooltip}>
        <Button
          type="button"
          variant={variant}
          size="sm"
          className={buttonClassName}
          disabled
        >
          {content}
        </Button>
      </DisabledTooltip>
    )
  }

  return (
    <Button variant={variant} size="sm" className={buttonClassName} asChild>
      <Link
        to="/projects/$projectId/ai/generations"
        params={{ projectId }}
        search={getCreateGenerationSearch(prefill)}
        {...analyticsAttrs('create-generation')}
      >
        {content}
      </Link>
    </Button>
  )
}

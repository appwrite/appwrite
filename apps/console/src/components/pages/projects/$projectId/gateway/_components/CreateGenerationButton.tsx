import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { DisabledTooltip } from './DisabledTooltip'

/**
 * What the create generation drawer of the AI page opens with: a model, as
 * `<providerId>/<model>`, or a provider to pick a model of.
 */
export type CreateGenerationPrefill = { model: string } | { provider: string }

export function getCreateGenerationSearch(prefill: CreateGenerationPrefill) {
  return { create: 'text' as const, ...prefill }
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
 * Link from the Gateway to the AI page's create generation drawer, prefilled
 * with a provider or a model. Renders nothing while the AI product is off.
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
  const { features } = useConsoleProfile()
  if (!features.ai) return null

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
        to="/projects/$projectId/ai"
        params={{ projectId }}
        search={getCreateGenerationSearch(prefill)}
        {...analyticsAttrs('create-generation')}
      >
        {content}
      </Link>
    </Button>
  )
}

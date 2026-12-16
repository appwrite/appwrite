import { useMemo } from 'react'
import { Key } from 'lucide-react'
import {
  ProductEmptyStateCreateButton,
  ProductEmptyStateSteps,
  ProductEmptyStateVisual,
  type ProductEmptyStateStep,
} from '@/components/global/shared/ProductEmptyState'
import { GatewayProviderIcon } from '@/components/global/shared/GatewayProviderIcon'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  AI_GENERATION_TYPE_ICONS,
  AI_GENERATION_TYPES,
} from '@/lib/ai/generations'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { GATEWAY_PRODUCT_ICON } from '@/lib/gateway/product-icon'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** Decorative generation: the model, a prompt and its answer, and what it used. */
function GenerationVisual() {
  const t = useT()
  return (
    <ProductEmptyStateVisual className="px-6 py-8">
      <div className="overflow-hidden rounded-xl border border-border bg-card text-start shadow-xl">
        <div className="flex items-center gap-2 border-b border-border bg-muted/40 px-4 py-3">
          <GatewayProviderIcon type="appwrite" size="sm" />
          <span dir="ltr" className="font-mono text-[12px] text-foreground">
            appwrite/gpt-5.2
          </span>
          <Badge variant="completed" className="ms-auto text-[10px]">
            {t('Completed')}
          </Badge>
        </div>
        <div className="space-y-4 px-4 py-4">
          <div className="ms-auto w-3/5 space-y-1.5 rounded-lg bg-muted px-3 py-2.5">
            <span className="block h-1.5 w-full rounded-full bg-muted-foreground/30" />
            <span className="block h-1.5 w-2/3 rounded-full bg-muted-foreground/30" />
          </div>
          <div className="space-y-2">
            <span className="block h-2 w-11/12 rounded-sm bg-foreground/60" />
            <span className="block h-2 w-full rounded-sm bg-foreground/60" />
            <span className="flex items-center gap-1">
              <span className="block h-2 w-2/5 rounded-sm bg-foreground/60" />
              <span className="block h-3 w-0.5 rounded-full bg-[var(--brand-cta)]" />
            </span>
          </div>
        </div>
        <div
          dir="ltr"
          className="flex items-center gap-4 border-t border-border px-4 py-2.5 font-mono text-[10px] tabular-nums text-muted-foreground"
        >
          <span>42 → 18 tokens</span>
          <span>0.84s</span>
        </div>
      </div>

      <div
        dir="ltr"
        className="absolute bottom-0 end-0 w-56 rounded-lg border border-border bg-popover p-2.5 text-start font-mono text-[10px] leading-relaxed shadow-lg"
      >
        <div className="text-muted-foreground">
          <span className="text-[var(--brand-cta)]">await</span>{' '}
          <span className="text-foreground">ai.createTextGeneration</span>
          {'({'}
        </div>
        <div className="ps-3 text-muted-foreground">
          model:{' '}
          <span className="text-emerald-600 dark:text-emerald-400">
            &apos;appwrite/gpt-5.2&apos;
          </span>
          ,
        </div>
        <div className="ps-3 text-muted-foreground">messages,</div>
        <div className="text-muted-foreground">{'})'}</div>
      </div>

      <div className="absolute start-0 top-0 flex items-center gap-1 rounded-lg border border-border bg-popover p-1 shadow-lg">
        {AI_GENERATION_TYPES.map((type, index) => {
          const Icon = AI_GENERATION_TYPE_ICONS[type]
          return (
            <span
              key={type}
              className={cn(
                'flex h-6 w-6 items-center justify-center rounded-md',
                index === 0
                  ? 'bg-foreground text-background'
                  : 'text-muted-foreground',
              )}
            >
              <Icon className="h-3.5 w-3.5" />
            </span>
          )
        })}
      </div>
    </ProductEmptyStateVisual>
  )
}

export function GenerationsEmptyState({
  projectId,
  onCreate,
  createDisabled = false,
  createDisabledTooltip,
  onConnect,
  showGateway,
}: {
  projectId: string
  onCreate?: () => void
  createDisabled?: boolean
  createDisabledTooltip?: string
  /** Opens the Connect dialog on its AI tab. Disabled when left out. */
  onConnect?: () => void
  /** Whether the Gateway product is on, so the provider step can link to it. */
  showGateway: boolean
}) {
  const t = useT()
  const steps = useMemo<ProductEmptyStateStep[]>(() => {
    const params = { projectId }
    return [
      {
        icon: Key,
        title: 'Create an API key',
        description:
          'Give a server API key the ai.generations.write scope. Appwrite models work right away, with no provider setup.',
        link: { to: '/projects/$projectId/api-keys', params },
      },
      {
        icon: AI_PRODUCT_ICON,
        title: 'Create a generation',
        description:
          'Call ai.createTextGeneration() from a server SDK, or point any OpenAI-compatible tool at your project.',
      },
      {
        icon: GATEWAY_PRODUCT_ICON,
        title: 'Bring your own provider',
        description:
          'Add your OpenAI, Anthropic, Gemini or OpenRouter key and call its models as <providerId>/<model>.',
        ...(showGateway
          ? { link: { to: '/projects/$projectId/gateway', params } }
          : {}),
      },
    ]
  }, [projectId, showGateway])

  return (
    <div className="@container py-6 sm:py-10">
      <div className="grid items-center gap-12 @3xl:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] @3xl:gap-10 @5xl:gap-14">
        <div className="text-start">
          <span className="flex h-11 w-11 items-center justify-center rounded-lg border border-border bg-muted text-muted-foreground">
            <AI_PRODUCT_ICON className="h-5 w-5" />
          </span>
          <h2 className="mt-6 text-[28px] font-semibold leading-tight tracking-tight text-foreground">
            {t('Generate with AI')}
          </h2>
          <p className="mt-3 max-w-md text-[14px] leading-relaxed text-muted-foreground">
            {t(
              'Generate text, images, speech and video from your backend with one API key. Every request is logged here with its tokens, duration and status.',
            )}
          </p>
          <div className="mt-7 flex flex-wrap items-center gap-2">
            <ProductEmptyStateCreateButton
              onClick={onCreate}
              disabled={createDisabled}
              disabledTooltip={createDisabledTooltip}
            >
              {t('Create generation')}
            </ProductEmptyStateCreateButton>
            <Button
              variant="outline"
              className="h-9 text-[13px]"
              onClick={onConnect}
              disabled={!onConnect}
            >
              {t('Connect')}
            </Button>
          </div>
        </div>
        <div className="order-first w-full max-w-md @3xl:order-none @3xl:max-w-none">
          <GenerationVisual />
        </div>
      </div>
      <ProductEmptyStateSteps steps={steps} />
    </div>
  )
}

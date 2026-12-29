import type { Ref } from 'react'
import type { Models } from '@appwrite.io/console'
import { Badge } from '@/components/ui/badge'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { PaymentMethodBrandAvatar } from '@/components/global/shared/PaymentMethodBrandAvatar'
import {
  PaymentMethodForm,
  type PaymentMethodFormHandle,
} from '@/components/pages/organizations/$orgId/billing/PaymentMethodForm'
import {
  formatCardExpiry,
  formatPaymentCardBrand,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'

export type PaymentSource = 'saved' | 'new'

// Side by side (lg), both tab panels share one grid cell so the column keeps
// the taller one's height. Stacked on a phone, the hidden one collapses
// instead of leaving a gap above the button.
const STACKED_PANEL =
  '[grid-area:1/1] data-[state=inactive]:invisible max-lg:data-[state=inactive]:hidden'

/**
 * The checkout's payment method. With saved cards, two tabs (saved first, and
 * open by default); without any, the card form alone, already open. The
 * checkout's own button saves a new card through `formRef`.
 */
export function PaymentDetails({
  savedMethods,
  defaultMethodId,
  source,
  onSourceChange,
  selectedMethodId,
  onSelectMethod,
  organizationId,
  formRef,
  onAddressCountryChange,
  onCardError,
  disabled,
}: {
  /** Completed cards on the account. */
  savedMethods: Models.PaymentMethod[]
  /** The organization's current card, marked as its default. */
  defaultMethodId?: string | null
  source: PaymentSource
  onSourceChange: (source: PaymentSource) => void
  selectedMethodId: string | undefined
  onSelectMethod: (id: string) => void
  organizationId?: string
  formRef: Ref<PaymentMethodFormHandle>
  onAddressCountryChange: (country: string) => void
  onCardError: (error: unknown) => void
  disabled: boolean
}) {
  const t = useT()
  const hasSaved = savedMethods.length > 0

  const newCard = (
    <PaymentMethodForm
      open
      organizationId={organizationId}
      variant="embedded"
      handleRef={formRef}
      onAddressCountryChange={onAddressCountryChange}
      onError={onCardError}
    />
  )

  return (
    <div className="flex flex-col gap-5">
      <h2 className="text-[15px] font-semibold text-foreground">
        {t('Payment method')}
      </h2>

      {hasSaved ? (
        <Tabs
          value={source}
          onValueChange={(value) => onSourceChange(value as PaymentSource)}
          className="gap-4"
        >
          <TabsList className="w-full">
            <TabsTrigger value="saved" disabled={disabled}>
              {t('Saved cards')}
            </TabsTrigger>
            <TabsTrigger value="new" disabled={disabled}>
              {t('New card')}
            </TabsTrigger>
          </TabsList>
          {/* Both panels stay mounted, so switching tabs never moves the
              page and the card form is ready before anyone opens it. */}
          <div className="grid">
            <TabsContent
              value="saved"
              forceMount
              inert={source !== 'saved'}
              className={STACKED_PANEL}
            >
              <SavedCards
                methods={savedMethods}
                defaultMethodId={defaultMethodId}
                selectedId={selectedMethodId}
                onSelect={onSelectMethod}
                disabled={disabled}
              />
            </TabsContent>
            <TabsContent
              value="new"
              forceMount
              inert={source !== 'new'}
              className={STACKED_PANEL}
            >
              {newCard}
            </TabsContent>
          </div>
        </Tabs>
      ) : (
        newCard
      )}
    </div>
  )
}

function SavedCards({
  methods,
  defaultMethodId,
  selectedId,
  onSelect,
  disabled,
}: {
  methods: Models.PaymentMethod[]
  defaultMethodId?: string | null
  selectedId: string | undefined
  onSelect: (id: string) => void
  disabled: boolean
}) {
  const t = useT()
  return (
    <div role="radiogroup" aria-label={t('Saved cards')} className="space-y-2">
      {methods.map((method) => {
        const selected = method.$id === selectedId
        const expired = method.expired === true
        return (
          <button
            key={method.$id}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={disabled || expired}
            onClick={() => onSelect(method.$id)}
            className={cn(
              'flex w-full cursor-pointer items-center gap-3 rounded-lg border px-3.5 py-3 text-start transition-colors disabled:cursor-not-allowed disabled:opacity-60',
              selected
                ? 'border-primary bg-background'
                : 'border-border bg-background/40 hover:border-foreground/20',
            )}
          >
            <span
              className={cn(
                'flex size-4 shrink-0 items-center justify-center rounded-full border',
                selected ? 'border-primary' : 'border-muted-foreground/40',
              )}
              aria-hidden
            >
              {selected ? (
                <span className="size-2 rounded-full bg-primary" />
              ) : null}
            </span>
            <span className="flex size-8 shrink-0 items-center justify-center rounded-md border border-border bg-card">
              <PaymentMethodBrandAvatar brand={method.brand} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[13px] font-medium text-foreground">
                {formatPaymentCardBrand(method.brand)} •••• {method.last4}
              </span>
              <span className="block text-[12px] text-muted-foreground">
                {expired
                  ? t('Expired')
                  : method.expiryMonth && method.expiryYear
                    ? t('Expires {date}').replace(
                        '{date}',
                        formatCardExpiry(method.expiryMonth, method.expiryYear),
                      )
                    : method.name}
              </span>
            </span>
            {method.$id === defaultMethodId ? (
              <Badge
                variant="secondary"
                className="h-5 shrink-0 px-2 text-[10px] font-medium"
              >
                {t('Default')}
              </Badge>
            ) : null}
          </button>
        )
      })}
    </div>
  )
}

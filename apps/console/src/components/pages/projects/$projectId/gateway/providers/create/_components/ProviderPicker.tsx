import { ChevronRight } from 'lucide-react'
import { GatewayProviderIcon } from '@/components/global/shared/GatewayProviderIcon'
import type { GatewayProviderCreateType } from '@/lib/appwrite/gateway'
import {
  GATEWAY_PROVIDER_CREATE_TYPES,
  GATEWAY_PROVIDER_TYPES,
} from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getProviderTypeName } from '../../../_components/use-gateway-access'

interface ProviderPickerProps {
  onPick: (type: GatewayProviderCreateType) => void
}

/** First step of the wizard: the types of provider a project can add. */
export function ProviderPicker({ onPick }: ProviderPickerProps) {
  const t = useT()

  return (
    <div className="space-y-6">
      <p className="text-[13px] text-muted-foreground">
        {t(
          'Add a provider to bring your own key (BYOK). Generations sent through it use your key and are billed by the provider, not by Appwrite.',
        )}
      </p>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {GATEWAY_PROVIDER_CREATE_TYPES.map((type) => (
          <button
            key={type}
            type="button"
            onClick={() => onPick(type)}
            className={cn(
              'group flex w-full cursor-pointer items-center gap-3 rounded-xl border border-border bg-card/50 p-4 text-start transition-all',
              'hover:border-border/80 hover:bg-card/60',
              'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
            )}
          >
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground">
              <GatewayProviderIcon type={type} size="lg" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="truncate text-[14px] font-medium text-foreground">
                {getProviderTypeName(type, t)}
              </p>
              <p className="truncate text-[12px] text-muted-foreground">
                {t(GATEWAY_PROVIDER_TYPES[type].description)}
              </p>
            </div>
            <ChevronRight className="h-4 w-4 shrink-0 text-muted-foreground/60 group-hover:text-foreground" />
          </button>
        ))}
      </div>
    </div>
  )
}

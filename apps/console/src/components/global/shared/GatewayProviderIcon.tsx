import { Cpu } from 'lucide-react'
import type { GatewayProviderType } from '@/lib/appwrite/gateway'
import { PUBLIC_ICON_MUTED_CLASSES } from '@/lib/public-icon-classes'
import { cn } from '@/lib/utils'

interface GatewayProviderIconProps {
  /**
   * Company or service of the provider (`GatewayProvider.provider`), such as
   * `openai` or `anthropic`. Resolves the logo: the provider's own name is the
   * user's.
   */
  type?: GatewayProviderType | string | null
  className?: string
  size?: 'sm' | 'md' | 'lg'
}

const sizeClasses = {
  sm: 'h-4 w-4',
  md: 'h-5 w-5',
  lg: 'h-6 w-6',
}

// Monotone logos under /public/icons, as Messaging providers have them.
const providerIconMap: Record<string, string> = {
  appwrite: 'appwrite.svg',
  openai: 'chatgpt.svg',
  anthropic: 'anthropic.svg',
  gemini: 'gemini.svg',
  openrouter: 'openrouter.svg',
}

/** Logo of a Gateway provider's company. A custom provider has none, so it gets a neutral icon. */
export function GatewayProviderIcon({
  type,
  className,
  size = 'md',
}: GatewayProviderIconProps) {
  const iconFile = providerIconMap[type?.toLowerCase().trim() ?? '']
  const sizeClass = sizeClasses[size]

  if (iconFile) {
    return (
      <img
        src={`/icons/${iconFile}`}
        alt=""
        className={cn(
          sizeClass,
          'shrink-0',
          PUBLIC_ICON_MUTED_CLASSES,
          className,
        )}
      />
    )
  }

  return (
    <Cpu
      className={cn(sizeClass, 'shrink-0 text-muted-foreground', className)}
      aria-hidden
    />
  )
}

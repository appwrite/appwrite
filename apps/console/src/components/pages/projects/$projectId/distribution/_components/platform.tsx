import { Apple, Smartphone } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import {
  DistributionFramework,
  DistributionPlatform,
  DistributionProvider,
} from '@appwrite.io/console'
import { cn } from '@/lib/utils'

export const PLATFORMS = [
  DistributionPlatform.Ios,
  DistributionPlatform.Android,
] as const

export const FRAMEWORKS = [
  DistributionFramework.Flutter,
  DistributionFramework.Reactnative,
  DistributionFramework.Android,
  DistributionFramework.Ios,
] as const

const FRAMEWORK_PLATFORMS: Record<
  DistributionFramework,
  readonly DistributionPlatform[]
> = {
  [DistributionFramework.Flutter]: [
    DistributionPlatform.Ios,
    DistributionPlatform.Android,
  ],
  [DistributionFramework.Reactnative]: [
    DistributionPlatform.Ios,
    DistributionPlatform.Android,
  ],
  [DistributionFramework.Android]: [DistributionPlatform.Android],
  [DistributionFramework.Ios]: [DistributionPlatform.Ios],
}

export const PLATFORM_PROVIDERS: Record<
  DistributionPlatform,
  DistributionProvider
> = {
  [DistributionPlatform.Ios]: DistributionProvider.Apple,
  [DistributionPlatform.Android]: DistributionProvider.Google,
}

const PLATFORM_ICONS: Record<DistributionPlatform, LucideIcon> = {
  [DistributionPlatform.Ios]: Apple,
  [DistributionPlatform.Android]: Smartphone,
}

const PLATFORM_LABELS: Record<DistributionPlatform, string> = {
  [DistributionPlatform.Ios]: 'iOS',
  [DistributionPlatform.Android]: 'Android',
}

const FRAMEWORK_LABELS: Record<DistributionFramework, string> = {
  [DistributionFramework.Flutter]: 'Flutter',
  [DistributionFramework.Reactnative]: 'React Native',
  [DistributionFramework.Android]: 'Android',
  [DistributionFramework.Ios]: 'iOS',
}

const PROVIDER_LABELS: Record<DistributionProvider, string> = {
  [DistributionProvider.Apple]: 'App Store Connect',
  [DistributionProvider.Google]: 'Google Play',
}

export function frameworkPlatforms(
  framework: DistributionFramework,
): DistributionPlatform[] {
  return [...FRAMEWORK_PLATFORMS[framework]]
}

export function platformLabel(platform: DistributionPlatform): string {
  return PLATFORM_LABELS[platform]
}

export function frameworkLabel(framework: DistributionFramework): string {
  return FRAMEWORK_LABELS[framework]
}

export function providerLabel(provider: DistributionProvider): string {
  return PROVIDER_LABELS[provider]
}

export function PlatformIcon({
  platform,
  className,
}: {
  platform: DistributionPlatform
  className?: string
}) {
  const Icon = PLATFORM_ICONS[platform]
  return (
    <Icon
      className={cn('h-4 w-4', className)}
      aria-label={platformLabel(platform)}
    />
  )
}

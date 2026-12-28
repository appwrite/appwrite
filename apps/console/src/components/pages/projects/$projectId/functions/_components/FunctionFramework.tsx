import { FrameworkIcon } from '@/components/global/shared/FrameworkIcon'
import { useFunctionFrameworks } from '@/lib/react-query/hooks'

/** Pass `framework` only when `useFrameworkName` knows it, so nothing shows while the feature flag is off. */
export function FrameworkCornerBadge({
  framework,
}: {
  framework: string | null | undefined
}) {
  if (!framework) return null

  return (
    <span
      className="absolute -bottom-1 -right-1 flex h-4 w-4 items-center justify-center rounded-full border border-border bg-card"
      aria-hidden
    >
      <FrameworkIcon framework={framework} size="sm" className="h-2.5 w-2.5" />
    </span>
  )
}

/** Empty for an unknown key, and for every key while the feature flag is off (the list is empty then). */
export function useFrameworkName(projectId: string | null | undefined) {
  const { frameworks } = useFunctionFrameworks(projectId)

  return (key: string | null | undefined): string =>
    frameworks.find((f) => f.key === key)?.name ?? ''
}

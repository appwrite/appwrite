import { useState, useEffect } from 'react'
import {
  getActiveProfile,
  getActiveProfileWithoutDebugOverride,
  subscribeToProfileChange,
  type ConsoleProfile,
  type ConsoleProfileFeatures,
} from '@/lib/console-profiles'

function areConsoleProfilesEqual(
  a: ConsoleProfile,
  b: ConsoleProfile,
): boolean {
  if (a === b) return true
  if (a.id !== b.id) return false
  const keys = Object.keys(a.features) as Array<keyof ConsoleProfileFeatures>
  for (const key of keys) {
    if (a.features[key] !== b.features[key]) return false
  }
  return true
}

/**
 * Hook to access the current console profile and feature flags.
 * Re-renders when the profile or any feature override changes (e.g. via debug menu).
 */
export function useConsoleProfile() {
  // Do not read debug localStorage during useState init — that diverges from SSR and
  // causes hydration mismatches (e.g. footer product links when feature flags differ).
  const [profile, setProfile] = useState<ConsoleProfile>(
    getActiveProfileWithoutDebugOverride,
  )

  useEffect(() => {
    const sync = () => {
      const next = getActiveProfile()
      setProfile((prev) => (areConsoleProfilesEqual(prev, next) ? prev : next))
    }
    sync()
    return subscribeToProfileChange(sync)
  }, [])

  return {
    profileId: profile.id,
    profile,
    features: profile.features,
    isCloud: profile.id === 'cloud',
    isSelfHosted: profile.id === 'self-hosted',
  }
}

/**
 * Hook to check if a specific feature is enabled.
 */
export function useFeatureEnabled(
  feature: keyof ConsoleProfileFeatures,
): boolean {
  const { features } = useConsoleProfile()
  return features[feature]
}

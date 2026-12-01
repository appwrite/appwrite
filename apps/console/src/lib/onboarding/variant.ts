/**
 * Which onboarding new accounts get. Until the sign-up flow (`/onboarding`)
 * launches, it is picked per browser in Debug → Onboarding; everyone else
 * keeps the current onboarding: the organization overview and the project's
 * Get started checklist. The sign-up flow is Cloud-only (its credits apply to
 * Pro), so self-hosted always gets the current one.
 */

import { useSyncExternalStore } from 'react'
import { isCloudProfile } from '@/lib/console-profiles'

export const ONBOARDING_VARIANTS = ['current', 'signup'] as const

export type OnboardingVariant = (typeof ONBOARDING_VARIANTS)[number]

export const DEFAULT_ONBOARDING_VARIANT: OnboardingVariant = 'current'

const STORAGE_KEY = 'debug:onboardingVariant'
const CHANGE_EVENT = 'appwrite:onboarding-variant-change'

function getStorage(): Storage | null {
  if (typeof window === 'undefined') return null
  try {
    return window.localStorage
  } catch {
    return null
  }
}

export function isOnboardingVariant(
  value: unknown,
): value is OnboardingVariant {
  return (
    typeof value === 'string' &&
    (ONBOARDING_VARIANTS as readonly string[]).includes(value)
  )
}

/** The variant picked in Debug → Onboarding, before the Cloud check. */
function readPickedOnboardingVariant(): OnboardingVariant {
  try {
    const raw = getStorage()?.getItem(STORAGE_KEY)
    return isOnboardingVariant(raw) ? raw : DEFAULT_ONBOARDING_VARIANT
  } catch {
    return DEFAULT_ONBOARDING_VARIANT
  }
}

/** The onboarding this browser runs. */
export function readOnboardingVariant(): OnboardingVariant {
  return isCloudProfile() ? readPickedOnboardingVariant() : 'current'
}

export function setOnboardingVariant(variant: OnboardingVariant) {
  const storage = getStorage()
  if (!storage) return
  try {
    if (variant === DEFAULT_ONBOARDING_VARIANT) storage.removeItem(STORAGE_KEY)
    else storage.setItem(STORAGE_KEY, variant)
  } catch {
    return
  }
  window.dispatchEvent(new CustomEvent(CHANGE_EVENT))
}

function subscribe(listener: () => void) {
  const handleStorage = (event: StorageEvent) => {
    if (event.key === STORAGE_KEY) listener()
  }
  window.addEventListener(CHANGE_EVENT, listener)
  window.addEventListener('storage', handleStorage)
  return () => {
    window.removeEventListener(CHANGE_EVENT, listener)
    window.removeEventListener('storage', handleStorage)
  }
}

export function useOnboardingVariant(): OnboardingVariant {
  return useSyncExternalStore(
    subscribe,
    readOnboardingVariant,
    () => DEFAULT_ONBOARDING_VARIANT,
  )
}

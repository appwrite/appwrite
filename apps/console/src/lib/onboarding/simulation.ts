/**
 * Debug simulation of the onboarding flow: the real `/onboarding` screens run as a
 * brand-new account would see them, but progress lives in this browser
 * (localStorage) instead of account prefs, and the project and API key are
 * mocked. Started from Debug → Onboarding or Debug → Demos.
 */

import { useSyncExternalStore } from 'react'
import {
  EMPTY_ONBOARDING_PREFS,
  type OnboardingPrefs,
} from '@/lib/user-prefs-keys'
import {
  startOnboardingPrefs,
  type OnboardingStepId,
} from '@/lib/onboarding/flow'
import {
  isOnboardingRewardId,
  type OnboardingRewardId,
} from '@/lib/onboarding/rewards'

const STORAGE_KEY = 'debug:onboardingSimulation'
const CHANGE_EVENT = 'onboardingSimulationChange'

export type OnboardingSimulationScenario = {
  /** The organization already has projects, so the project step lists them. */
  hasProjects: boolean
  /** An MCP client is already authorized, so the connect step shows it connected. */
  agentConnected: boolean
  /** The project has received its first API request. */
  firstRequest: boolean
}

export type OnboardingSimulatedProject = {
  $id: string
  name: string
  region: string
}

export type OnboardingSimulation = {
  prefs: OnboardingPrefs
  scenario: OnboardingSimulationScenario
  /** Projects created during the simulation. */
  createdProjects: OnboardingSimulatedProject[]
  /** Credits "claimed" during the simulation; Cloud is never called. */
  rewards: OnboardingRewardId[]
}

export const DEFAULT_ONBOARDING_SIMULATION_SCENARIO: OnboardingSimulationScenario =
  {
    hasProjects: false,
    agentConnected: false,
    firstRequest: false,
  }

/** Shown on the project step when the scenario has existing projects. */
export const ONBOARDING_SIMULATED_EXISTING_PROJECTS: OnboardingSimulatedProject[] =
  [
    { $id: 'demo-storefront', name: 'Storefront', region: 'fra' },
    { $id: 'demo-mobile-app', name: 'Mobile app', region: 'nyc' },
  ]

function getStorage(): Storage | null {
  if (typeof window === 'undefined') return null
  try {
    return window.localStorage
  } catch {
    return null
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}

function parseSimulation(raw: string | null): OnboardingSimulation | null {
  if (!raw) return null
  try {
    const parsed: unknown = JSON.parse(raw)
    if (!isRecord(parsed) || !isRecord(parsed.prefs)) return null
    const scenario = isRecord(parsed.scenario) ? parsed.scenario : {}
    return {
      prefs: {
        ...EMPTY_ONBOARDING_PREFS,
        ...(parsed.prefs as OnboardingPrefs),
      },
      scenario: {
        hasProjects: scenario.hasProjects === true,
        agentConnected: scenario.agentConnected === true,
        firstRequest: scenario.firstRequest === true,
      },
      createdProjects: Array.isArray(parsed.createdProjects)
        ? (parsed.createdProjects as OnboardingSimulatedProject[]).filter(
            (project) => isRecord(project) && typeof project.$id === 'string',
          )
        : [],
      rewards: Array.isArray(parsed.rewards)
        ? parsed.rewards.filter(isOnboardingRewardId)
        : [],
    }
  } catch {
    return null
  }
}

export function readOnboardingSimulation(): OnboardingSimulation | null {
  return getSimulationSnapshot()
}

export function isOnboardingSimulationActive(): boolean {
  return readOnboardingSimulation() !== null
}

function writeOnboardingSimulation(simulation: OnboardingSimulation | null) {
  const storage = getStorage()
  if (!storage) return
  if (simulation) {
    storage.setItem(STORAGE_KEY, JSON.stringify(simulation))
  } else {
    storage.removeItem(STORAGE_KEY)
  }
  window.dispatchEvent(new CustomEvent(CHANGE_EVENT))
}

/** Begin as a brand-new account, optionally on a later step. */
export function startOnboardingSimulation(options?: {
  scenario?: Partial<OnboardingSimulationScenario>
  step?: OnboardingStepId
}): OnboardingSimulation {
  const previous = readOnboardingSimulation()
  const simulation: OnboardingSimulation = {
    prefs: {
      ...startOnboardingPrefs(),
      ...(options?.step ? { step: options.step } : {}),
    },
    scenario: {
      ...DEFAULT_ONBOARDING_SIMULATION_SCENARIO,
      ...previous?.scenario,
      ...options?.scenario,
    },
    createdProjects: [],
    rewards: [],
  }
  writeOnboardingSimulation(simulation)
  return simulation
}

export function updateOnboardingSimulation(
  update: (current: OnboardingSimulation) => OnboardingSimulation,
) {
  const current = readOnboardingSimulation()
  if (!current) return
  writeOnboardingSimulation(update(current))
}

export function setOnboardingSimulationScenario(
  patch: Partial<OnboardingSimulationScenario>,
) {
  updateOnboardingSimulation((current) => ({
    ...current,
    scenario: { ...current.scenario, ...patch },
  }))
}

export function stopOnboardingSimulation() {
  writeOnboardingSimulation(null)
}

export function subscribeOnboardingSimulation(listener: () => void) {
  if (typeof window === 'undefined') return () => undefined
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

let snapshotRaw: string | null | undefined
let snapshotValue: OnboardingSimulation | null = null

/** Stable snapshot for `useSyncExternalStore`: re-parsed only when storage changes. */
function getSimulationSnapshot(): OnboardingSimulation | null {
  const raw = getStorage()?.getItem(STORAGE_KEY) ?? null
  if (raw !== snapshotRaw) {
    snapshotRaw = raw
    snapshotValue = parseSimulation(raw)
  }
  return snapshotValue
}

/**
 * Current simulation, or null. Client renders read storage synchronously, so
 * the live flow never starts writing prefs before the simulation is known.
 */
export function useOnboardingSimulation(): OnboardingSimulation | null {
  return useSyncExternalStore(
    subscribeOnboardingSimulation,
    getSimulationSnapshot,
    () => null,
  )
}

/** Mock secret shown when the simulation "creates" an API key. */
export function createSimulatedApiKeySecret(): string {
  const bytes = new Uint8Array(32)
  globalThis.crypto.getRandomValues(bytes)
  return `standard_${Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('')}`
}

/** Mock project id in the format Appwrite generates (`ID.unique()`). */
export function createSimulatedProjectId(): string {
  const bytes = new Uint8Array(10)
  globalThis.crypto.getRandomValues(bytes)
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0'))
    .join('')
    .slice(0, 20)
}

import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  queryOptions,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query'
import { AppwriteException, Query, type Models } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { createAccountReward } from '@/lib/appwrite/rewards'
import { organizationQueryOptions } from '@/lib/react-query/hooks/organizations'
import {
  changeAccountPrefs,
  commitConsoleAccountToCaches,
  getConsoleAccountFromCache,
  syncConsoleAccountAfterMutation,
  type ConsoleAccountCache,
} from '@/lib/react-query/hooks/auth'
import {
  mergeOnboardingPrefsIntoPrefs,
  parseOnboardingPrefs,
  type UserPrefs,
  type OnboardingPrefs,
} from '@/lib/user-prefs-keys'
import {
  getClaimedOnboardingRewards,
  getOnboardingRewardCouponId,
  isEligibleForOnboardingRewards,
  ONBOARDING_REWARD_IDS,
  type OnboardingRewardId,
} from '@/lib/onboarding/rewards'
import {
  updateOnboardingSimulation,
  useOnboardingSimulation,
  type OnboardingSimulation,
} from '@/lib/onboarding/simulation'

function isAccountUser(
  value: ConsoleAccountCache | undefined,
): value is Models.User {
  return !!value && typeof value === 'object' && '$id' in value
}

/** Show the new onboarding progress right away, before the write lands. */
function patchOnboardingInCache(
  queryClient: QueryClient,
  onboarding: OnboardingPrefs,
) {
  const current = getConsoleAccountFromCache(queryClient)
  if (!isAccountUser(current)) return
  commitConsoleAccountToCaches(queryClient, {
    ...current,
    prefs: mergeOnboardingPrefsIntoPrefs(
      (current.prefs ?? {}) as UserPrefs,
      onboarding,
    ),
  } as Models.User)
}

/**
 * Save onboarding progress on the account. Reads the server's latest prefs
 * first, so keys written elsewhere (another tab, the sidebar) survive.
 */
export async function saveOnboardingPrefs(
  queryClient: QueryClient,
  onboarding: OnboardingPrefs,
): Promise<Models.User | undefined> {
  patchOnboardingInCache(queryClient, onboarding)
  const updated = await changeAccountPrefs(
    (latest) => mergeOnboardingPrefsIntoPrefs(latest as UserPrefs, onboarding),
    'onboarding',
    { force: true },
  )
  if (updated) {
    syncConsoleAccountAfterMutation(queryClient, { apiResult: updated })
  }
  return updated
}

/**
 * Onboarding flow progress and answers: account prefs normally, the browser's
 * debug simulation when one is running. `update` applies immediately and
 * saves in the background, so steps never wait on the network.
 */
export function useOnboardingPrefs(account: ConsoleAccountCache | undefined) {
  const queryClient = useQueryClient()
  const simulation = useOnboardingSimulation()
  const accountId = isAccountUser(account) ? account.$id : undefined
  /** Latest progress asked for, ahead of any write still in flight. */
  const intentRef = useRef<OnboardingPrefs | null>(null)

  useEffect(() => {
    intentRef.current = null
  }, [accountId])

  const livePrefs = useMemo(
    () => parseOnboardingPrefs(account?.prefs as UserPrefs | undefined),
    [account?.prefs],
  )

  const simulated = simulation !== null
  const prefs = simulation ? simulation.prefs : livePrefs

  const update = useCallback(
    (patch: Partial<OnboardingPrefs>) => {
      if (simulated) {
        updateOnboardingSimulation((current) => ({
          ...current,
          prefs: { ...current.prefs, ...patch },
        }))
        return
      }
      const base =
        intentRef.current ??
        parseOnboardingPrefs(
          getConsoleAccountFromCache(queryClient)?.prefs as
            | UserPrefs
            | undefined,
        )
      const next = { ...base, ...patch }
      intentRef.current = next
      saveOnboardingPrefs(queryClient, next)
        .then(() => {
          // A later answer may still be on its way; keep showing it.
          if (intentRef.current && intentRef.current !== next) {
            patchOnboardingInCache(queryClient, intentRef.current)
          }
        })
        .catch((error: unknown) => {
          console.error('[onboarding] failed to save progress', error)
        })
    },
    [queryClient, simulated],
  )

  return { prefs, simulated, simulation, update }
}

/** Rewards an organization's credits already hold. */
export function onboardingRewardsQueryOptions(orgId: string | null) {
  return queryOptions({
    // Under the organization's credits, so claiming refreshes billing too.
    queryKey: ['credits', 'organization', orgId, 'onboarding'],
    queryFn: async () => {
      const response = await sdk.forConsole.organizations.listCredits({
        organizationId: orgId!,
        queries: [
          Query.equal(
            'couponId',
            ONBOARDING_REWARD_IDS.map(getOnboardingRewardCouponId),
          ),
          Query.limit(ONBOARDING_REWARD_IDS.length),
        ],
        total: false,
      })
      return getClaimedOnboardingRewards(response.credits ?? [])
    },
    enabled: !!orgId,
    staleTime: 60 * 1000,
    retry: false,
  })
}

/** Cloud refused the account or organization, not just this one reward. */
function isRewardRefusal(error: unknown): boolean {
  return (
    error instanceof AppwriteException &&
    (error.type === 'reward_not_eligible' ||
      error.type === 'user_email_not_verified' ||
      error.type === 'general_access_forbidden' ||
      error.code === 401 ||
      error.code === 403)
  )
}

/**
 * Credits for the welcome step: which rewards the organization holds, and a
 * claim for every `earned` one it does not, once per page visit. Cloud
 * decides; a refusal hides the offer, and a reward claimed earlier (409)
 * counts as claimed. A simulation records claims in the browser instead.
 */
export function useOnboardingRewards({
  account,
  orgId,
  earned,
  simulation,
  onClaimed,
}: {
  account: ConsoleAccountCache | undefined
  orgId: string | null
  earned: OnboardingRewardId[]
  simulation: OnboardingSimulation | null
  /** A new claim landed (not one the organization held before). */
  onClaimed?: (rewardId: OnboardingRewardId) => void
}) {
  const queryClient = useQueryClient()
  const onClaimedRef = useRef(onClaimed)
  useEffect(() => {
    onClaimedRef.current = onClaimed
  }, [onClaimed])
  const simulated = simulation !== null
  const [refused, setRefused] = useState(false)
  /** Claimed on this visit, kept apart from refetches still in flight. */
  const [claimedNow, setClaimedNow] = useState<OnboardingRewardId[]>([])
  const attemptedRef = useRef(new Set<OnboardingRewardId>())

  const organizationQuery = useQuery({
    ...organizationQueryOptions(orgId),
    enabled: !simulated && !!orgId,
  })

  const eligible =
    simulated ||
    (!refused &&
      !!orgId &&
      isEligibleForOnboardingRewards(
        isAccountUser(account) ? account : undefined,
        organizationQuery.data,
      ))

  const query = useQuery({
    ...onboardingRewardsQueryOptions(orgId),
    enabled: eligible && !simulated && !!orgId,
  })

  const claimed = useMemo(() => {
    const held = simulation ? simulation.rewards : (query.data ?? [])
    return ONBOARDING_REWARD_IDS.filter(
      (id) => held.includes(id) || claimedNow.includes(id),
    )
  }, [claimedNow, query.data, simulation])

  const ready = simulated || query.isSuccess

  useEffect(() => {
    if (!eligible || !ready) return
    const markClaimed = (rewardId: OnboardingRewardId) => {
      setClaimedNow((current) =>
        current.includes(rewardId) ? current : [...current, rewardId],
      )
    }
    for (const rewardId of earned) {
      if (claimed.includes(rewardId) || attemptedRef.current.has(rewardId)) {
        continue
      }
      attemptedRef.current.add(rewardId)
      if (simulated) {
        updateOnboardingSimulation((current) =>
          current.rewards.includes(rewardId)
            ? current
            : { ...current, rewards: [...current.rewards, rewardId] },
        )
        onClaimedRef.current?.(rewardId)
        continue
      }
      createAccountReward(sdk.forConsole.client, {
        rewardId,
        organizationId: orgId!,
      })
        .then(() => {
          markClaimed(rewardId)
          onClaimedRef.current?.(rewardId)
          queryClient.invalidateQueries({
            queryKey: ['credits', 'organization', orgId],
          })
        })
        .catch((error: unknown) => {
          if (
            error instanceof AppwriteException &&
            error.type === 'reward_already_claimed'
          ) {
            markClaimed(rewardId)
          } else if (isRewardRefusal(error)) {
            setRefused(true)
          } else {
            // Left unclaimed; the next visit to the step tries again.
            console.error('[onboarding] failed to claim reward', error)
          }
        })
    }
  }, [claimed, earned, eligible, orgId, queryClient, ready, simulated])

  return { eligible, ready, claimed }
}

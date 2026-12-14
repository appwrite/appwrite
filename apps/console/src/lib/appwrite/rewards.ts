/**
 * Onboarding rewards (`POST /v1/account/rewards`). The route is new in Cloud
 * and in no generated SDK yet, so it is called directly; switch to
 * `sdk.forConsole.account.createReward` once the SDK carries it.
 */

import type { Client, Models } from '@appwrite.io/console'
import type { OnboardingRewardId } from '@/lib/onboarding/rewards'

/** Adds the reward's credits to an organization the account owns. */
export function createAccountReward(
  client: Client,
  params: { rewardId: OnboardingRewardId; organizationId: string },
): Promise<Models.Credit> {
  return client.call(
    'post',
    new URL(client.config.endpoint + '/account/rewards'),
    {
      'X-Appwrite-Project': client.config.project,
      'content-type': 'application/json',
    },
    params,
  ) as Promise<Models.Credit>
}

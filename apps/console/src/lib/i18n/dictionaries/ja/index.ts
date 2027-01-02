import { jaDatabasesDictionary } from './databases'
import { jaMongoDictionary } from './mongodb'
import { jaSitesDictionary } from './sites'
import { jaFunctionsDictionary } from './functions'
import { jaAuthStorageDictionary } from './auth-storage'
import { jaProjectMiscDictionary } from './project-misc'
import { jaDistributionDictionary } from './distribution'
import { jaOrganizationsDictionary } from './organizations'
import { jaAccountGlobalDictionary } from './account-global'
import { jaSharedUiDictionary } from './shared-ui'
import { jaMarketingDictionary } from './marketing'
import { jaProductPagesDictionary } from './product-pages'
import { jaPricingDictionary } from './pricing'
import { jaVideosDictionary } from './videos'
import { jaReviewsDictionary } from './reviews'
import { jaRewindDictionary } from './rewind'
import { jaSandboxesDictionary } from './sandboxes'
import { jaAIDictionary } from './ai'
import { jaAlternativesDictionary } from './alternatives'
import { jaEnterpriseDictionary } from './enterprise'
import { jaSolutionsDictionary } from './solutions'
import { jaCampaignsDictionary } from './campaigns'
import { jaOnboardingDictionary } from './onboarding'

/**
 * Merged Japanese dictionary keyed by English source strings.
 * Later entries override earlier ones on key collisions.
 */
export const jaDictionary: Record<string, string> = {
  ...jaRewindDictionary,
  ...jaCampaignsDictionary,
  ...jaEnterpriseDictionary,
  ...jaSolutionsDictionary,
  ...jaAlternativesDictionary,
  ...jaMarketingDictionary,
  ...jaProductPagesDictionary,
  ...jaPricingDictionary,
  ...jaSharedUiDictionary,
  ...jaAccountGlobalDictionary,
  ...jaOrganizationsDictionary,
  ...jaProjectMiscDictionary,
  ...jaDistributionDictionary,
  ...jaAuthStorageDictionary,
  ...jaFunctionsDictionary,
  ...jaSitesDictionary,
  ...jaDatabasesDictionary,
  ...jaMongoDictionary,
  ...jaVideosDictionary,
  ...jaReviewsDictionary,
  ...jaOnboardingDictionary,
  ...jaSandboxesDictionary,
  ...jaAIDictionary,
}

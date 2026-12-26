import { heDatabasesDictionary } from './databases'
import { heMongoDictionary } from './mongodb'
import { heSitesDictionary } from './sites'
import { heFunctionsDictionary } from './functions'
import { heAuthStorageDictionary } from './auth-storage'
import { heProjectMiscDictionary } from './project-misc'
import { heDistributionDictionary } from './distribution'
import { heOrganizationsDictionary } from './organizations'
import { heAccountGlobalDictionary } from './account-global'
import { heSharedUiDictionary } from './shared-ui'
import { heMarketingDictionary } from './marketing'
import { heProductPagesDictionary } from './product-pages'
import { hePricingDictionary } from './pricing'
import { heVideosDictionary } from './videos'
import { heReviewsDictionary } from './reviews'
import { heRewindDictionary } from './rewind'
import { heSandboxesDictionary } from './sandboxes'
import { heAIDictionary } from './ai'
import { heAlternativesDictionary } from './alternatives'
import { heEnterpriseDictionary } from './enterprise'
import { heSolutionsDictionary } from './solutions'
import { heCampaignsDictionary } from './campaigns'
import { heOnboardingDictionary } from './onboarding'

/**
 * Merged Hebrew dictionary keyed by English source strings.
 * Later entries override earlier ones on key collisions.
 */
export const heDictionary: Record<string, string> = {
  ...heRewindDictionary,
  ...heCampaignsDictionary,
  ...heEnterpriseDictionary,
  ...heSolutionsDictionary,
  ...heAlternativesDictionary,
  ...heMarketingDictionary,
  ...heProductPagesDictionary,
  ...hePricingDictionary,
  ...heSharedUiDictionary,
  ...heAccountGlobalDictionary,
  ...heOrganizationsDictionary,
  ...heProjectMiscDictionary,
  ...heDistributionDictionary,
  ...heAuthStorageDictionary,
  ...heFunctionsDictionary,
  ...heSitesDictionary,
  ...heDatabasesDictionary,
  ...heMongoDictionary,
  ...heVideosDictionary,
  ...heReviewsDictionary,
  ...heOnboardingDictionary,
  ...heSandboxesDictionary,
  ...heAIDictionary,
}

import { ptBrDatabasesDictionary } from './databases'
import { ptBrMongoDictionary } from './mongodb'
import { ptBrSitesDictionary } from './sites'
import { ptBrFunctionsDictionary } from './functions'
import { ptBrAuthStorageDictionary } from './auth-storage'
import { ptBrProjectMiscDictionary } from './project-misc'
import { ptBrOrganizationsDictionary } from './organizations'
import { ptBrAccountGlobalDictionary } from './account-global'
import { ptBrSharedUiDictionary } from './shared-ui'
import { ptBrMarketingDictionary } from './marketing'
import { ptBrProductPagesDictionary } from './product-pages'
import { ptBrPricingDictionary } from './pricing'
import { ptBrVideosDictionary } from './videos'
import { ptBrReviewsDictionary } from './reviews'
import { ptBrRewindDictionary } from './rewind'
import { ptBrSandboxesDictionary } from './sandboxes'
import { ptBrAIDictionary } from './ai'
import { ptBrAlternativesDictionary } from './alternatives'
import { ptBrEnterpriseDictionary } from './enterprise'
import { ptBrSolutionsDictionary } from './solutions'
import { ptBrCampaignsDictionary } from './campaigns'
import { ptBrOnboardingDictionary } from './onboarding'

/**
 * Merged Brazilian Portuguese dictionary keyed by English source strings.
 * Each key lives in one file only.
 */
export const ptBrDictionary: Record<string, string> = {
  ...ptBrRewindDictionary,
  ...ptBrCampaignsDictionary,
  ...ptBrEnterpriseDictionary,
  ...ptBrSolutionsDictionary,
  ...ptBrAlternativesDictionary,
  ...ptBrMarketingDictionary,
  ...ptBrProductPagesDictionary,
  ...ptBrPricingDictionary,
  ...ptBrSharedUiDictionary,
  ...ptBrAccountGlobalDictionary,
  ...ptBrOrganizationsDictionary,
  ...ptBrProjectMiscDictionary,
  ...ptBrAuthStorageDictionary,
  ...ptBrFunctionsDictionary,
  ...ptBrSitesDictionary,
  ...ptBrDatabasesDictionary,
  ...ptBrMongoDictionary,
  ...ptBrVideosDictionary,
  ...ptBrReviewsDictionary,
  ...ptBrOnboardingDictionary,
  ...ptBrSandboxesDictionary,
  ...ptBrAIDictionary,
}

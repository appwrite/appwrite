/**
 * RBAC helpers for route loaders.
 * Used to block analysts (and other read-only roles) from Security/Settings pages
 * before any content is rendered. Delegates to console-access-checks for consistent rules.
 */

import type { QueryClient } from '@tanstack/react-query'
import {
  getActiveProfileFeatures,
  isCloudProfile,
} from '@/lib/console-profiles'
import {
  canShowDatabaseSecuritySettings,
  canShowTableSecuritySettings,
  canShowProjectSettings,
  canShowAuthSecuritySettings,
  canShowProjectOAuth2Server,
  canShowBucketSecuritySettings,
  canShowFunctionSecuritySettings,
  canShowSiteSettingsTab,
  canShowVideoSettings,
  canShowTopicSettingsTab,
  canWriteMonitors,
  canAccessOrgSettingsOverview,
  canAccessOrgDomains,
  canShowOrgApiKeysSettings,
  canShowOrgSsoSettings,
  canShowGetStartedSection,
  canShowAgentMcpConnectCta,
  canCreateDatabase,
  canSeeActivityNav,
  canSeeProjectNavItem,
  canCreateDistributionApp,
  canWriteDistributionApp,
  canShowDistributionCredentials,
  canShowDistributionSubmissions,
  canAccessAITab,
  getFirstAllowedAIPath,
  AI_TABS,
  type AITab,
} from '@/lib/console-access-checks'
import {
  deriveAccessFromRolesScopes,
  type ConsoleAccess,
} from '@/lib/console-roles'

type ProjectData = { teamId?: string }

async function getProjectAccess(
  queryClient: QueryClient,
  projectId: string,
): Promise<ConsoleAccess | null> {
  const features = getActiveProfileFeatures()
  if (!features.orgRoles) return null

  const [{ projectQueryOptions }, { organizationScopesQueryOptions }] =
    await Promise.all([
      import('@/lib/react-query/hooks/projects'),
      import('@/lib/react-query/hooks/organizations'),
    ])

  const project = await queryClient.ensureQueryData(
    projectQueryOptions(projectId),
  )
  const teamId = (project as ProjectData)?.teamId
  if (!teamId) return null

  try {
    // Scoped to this project so project-specific roles resolve to their real
    // role; without the id the backend reports them as read-only analyst.
    const scopes = await queryClient.ensureQueryData(
      organizationScopesQueryOptions(teamId, projectId),
    )
    if (!scopes) return null
    return deriveAccessFromRolesScopes(scopes.roles, scopes.scopes)
  } catch {
    return null
  }
}

async function getOrganizationAccess(
  queryClient: QueryClient,
  organizationId: string,
): Promise<ConsoleAccess | null> {
  const features = getActiveProfileFeatures()
  if (!features.orgRoles) return null

  try {
    const { organizationScopesQueryOptions } = await import(
      '@/lib/react-query/hooks/organizations'
    )
    const scopes = await queryClient.ensureQueryData(
      organizationScopesQueryOptions(organizationId),
    )
    if (!scopes) return null
    return deriveAccessFromRolesScopes(scopes.roles, scopes.scopes)
  } catch {
    return null
  }
}

/** Database-level Security/Settings. */
export async function canAccessDatabaseSecuritySettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowDatabaseSecuritySettings(access, features)
}

/** Native Postgres database Settings tab. */
export async function canAccessPostgresDatabaseSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canCreateDatabase(access, features)
}

/** Native MySQL database Settings tab. */
export async function canAccessMysqlDatabaseSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canCreateDatabase(access, features)
}

/** Native MongoDB database Settings tab. */
export async function canAccessMongoDatabaseSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canCreateDatabase(access, features)
}

/** Table-level Security/Settings. */
export async function canAccessTableSecuritySettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowTableSecuritySettings(access, features)
}

/** Project-level Settings (overview, webhooks, domains, migrations, smtp). */
export async function canAccessProjectSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowProjectSettings(access, features)
}

/** Auth Security/Settings/Templates. */
export async function canAccessAuthSecuritySettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowAuthSecuritySettings(access, features)
}

export async function canAccessProjectOAuth2Server(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowProjectOAuth2Server(access, features)
}

/** Storage bucket Security/Settings and file Security. */
export async function canAccessBucketSecuritySettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowBucketSecuritySettings(access, features)
}

/** Function Security/Settings/Variables. */
export async function canAccessFunctionSecuritySettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowFunctionSecuritySettings(access, features)
}

/** Site Settings. */
export async function canAccessSiteSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowSiteSettingsTab(access, features)
}

/** Video Settings. */
export async function canAccessVideoSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowVideoSettings(access, features)
}

/** Messaging topic Settings. */
export async function canAccessTopicSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowTopicSettingsTab(access, features)
}

/** A monitor's Settings, for members who can change monitors. */
export async function canAccessMonitorSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  return canWriteMonitors(access, getActiveProfileFeatures())
}

/** Organization Settings overview (owner-only). */
export async function canAccessOrganizationSettings(
  queryClient: QueryClient,
  organizationId: string,
): Promise<boolean> {
  const access = await getOrganizationAccess(queryClient, organizationId)
  if (!access) return true
  return canAccessOrgSettingsOverview(access)
}

/** Organization Domains (view and manage). */
export async function canAccessOrganizationDomains(
  queryClient: QueryClient,
  organizationId: string,
): Promise<boolean> {
  if (!isCloudProfile()) return false
  const access = await getOrganizationAccess(queryClient, organizationId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canAccessOrgDomains(access, features)
}

/** Organization settings → Partners (org API keys). */
export async function canAccessOrganizationApiKeys(
  queryClient: QueryClient,
  organizationId: string,
): Promise<boolean> {
  const access = await getOrganizationAccess(queryClient, organizationId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowOrgApiKeysSettings(access, features)
}

/** Organization settings → Single sign-on. */
export async function canAccessOrganizationSso(
  queryClient: QueryClient,
  organizationId: string,
): Promise<boolean> {
  const access = await getOrganizationAccess(queryClient, organizationId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowOrgSsoSettings(access, features)
}

/** Project coding-agent MCP page (same audience as Connect). */
export async function canAccessProjectAgentConnect(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const features = getActiveProfileFeatures()
  if (!features.agents) return false
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  return canShowAgentMcpConnectCta(access, features)
}

/** Onboarding checklist (same audience as sidebar Get started). */
export async function canAccessProjectOnboarding(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowGetStartedSection(access, features)
}

/** Project Activity (audit logs). Requires `events.read`. */
export async function canAccessProjectActivity(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canSeeActivityNav(access, features)
}

export async function canAccessDistribution(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canSeeProjectNavItem(access, features, 'distribution')
}

export async function canAccessDistributionAppCreate(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canCreateDistributionApp(access, features)
}

export async function canAccessDistributionAppSettings(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canWriteDistributionApp(access, features)
}

export async function canAccessDistributionCredentials(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowDistributionCredentials(access, features)
}

export async function canAccessDistributionSubmissions(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return true
  const features = getActiveProfileFeatures()
  return canShowDistributionSubmissions(access, features)
}

/**
 * Where an AI tab the member can't open sends them: the first AI tab they
 * can. Null when they can open it.
 */
export async function getAITabRedirect(
  queryClient: QueryClient,
  projectId: string,
  tab: AITab,
): Promise<ReturnType<typeof getFirstAllowedAIPath> | null> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return null
  const features = getActiveProfileFeatures()
  if (canAccessAITab(access, features, tab)) return null
  return getFirstAllowedAIPath(access, features)
}

/** The AI tabs the member can open, in tab order. */
export async function getOpenAITabs(
  queryClient: QueryClient,
  projectId: string,
): Promise<AITab[]> {
  const access = await getProjectAccess(queryClient, projectId)
  if (!access) return [...AI_TABS]
  const features = getActiveProfileFeatures()
  return AI_TABS.filter((tab) => canAccessAITab(access, features, tab))
}

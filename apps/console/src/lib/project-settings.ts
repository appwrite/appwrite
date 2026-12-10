import {
  ProjectAuthMethodId,
  ProjectProtocolId,
  ProjectServiceId,
  ProjectPolicyId,
  Query,
  type Models,
} from '@appwrite.io/console'
import { queryOptions } from '@tanstack/react-query'
import { listConsoleProjects } from '@/lib/appwrite/console-projects'
import { sdk, setProjectRegion } from '@/lib/appwrite/sdk'
import { registerProjectStatus } from '@/lib/usage/paused-projects'
import {
  DEFAULT_PASSWORD_STRENGTH_POLICY,
  type PasswordStrengthPolicy,
} from '@/lib/password-strength'
import {
  DEFAULT_PASSKEY_POLICY,
  parsePasskeyPolicy,
  type PasskeyPolicy,
} from '@/lib/passkey-policy'

type ProjectPolicy = Models.PolicyList['policies'][number]

/** Policy IDs for email validation (not yet on ProjectPolicyId in all SDK builds). */
export const AuthEmailPolicyId = {
  DenyFreeEmail: 'deny-free-email',
  DenyAliasedEmail: 'deny-aliased-email',
  DenyDisposableEmail: 'deny-disposable-email',
  DenyCorporateEmail: 'deny-corporate-email',
} as const

/** Account switching (devices) policy ID (not yet on ProjectPolicyId in all SDK builds). */
export const AuthAccountDevicesPolicyId = 'account-devices'

export type PasswordPwnedPolicy = {
  /** Check passwords against known breaches and record the result on the user. */
  enabled: boolean
  /** Refuse a sign-in with a breached password until it is reset. */
  sessions: boolean
  /** Reject a breached password on sign-up or password change. */
  users: boolean
}

export type PasswordRotationPolicy = Pick<
  Models.PolicyPasswordRotation,
  'enabled' | 'maxAge'
>

export type ProjectAuthSecuritySnapshot = {
  authLimit: number
  authDuration: number
  authSessionsLimit: number
  authPasswordHistory: number
  authPasswordStrength: PasswordStrengthPolicy
  authPasswordDictionary: boolean
  authPersonalDataCheck: boolean
  /** Null when the server does not report a password-pwned policy. */
  authPasswordPwned: PasswordPwnedPolicy | null
  /** Null when the server does not report a password-rotation policy. */
  authPasswordRotation: PasswordRotationPolicy | null
  authSessionAlerts: boolean
  authInvalidateSessions: boolean
  authDenyFreeEmail: boolean
  authDenyAliasedEmail: boolean
  authDenyDisposableEmail: boolean
  authDenyCorporateEmail: boolean
  authDenyRealtimeGuests: boolean
  /** Account switching: a browser may hold several sessions and switch between them. */
  authAccountDevices: boolean
  authPasskey: PasskeyPolicy
  authMockNumbers: Array<{ phone: string; otp: string }>
  membershipsPrivacy: {
    userName: boolean
    userEmail: boolean
    mfa: boolean
    userId: boolean
    userPhone: boolean
  }
  /** Null when the server does not report an mfa-factors policy. */
  mfaFactors: {
    totp: boolean
    email: boolean
    phone: boolean
    custom: boolean
  } | null
}

const DEFAULT_AUTH_SECURITY: ProjectAuthSecuritySnapshot = {
  authLimit: 0,
  authDuration: 0,
  authSessionsLimit: 10,
  authPasswordHistory: 0,
  authPasswordStrength: DEFAULT_PASSWORD_STRENGTH_POLICY,
  authPasswordDictionary: false,
  authPersonalDataCheck: false,
  authPasswordPwned: null,
  authPasswordRotation: null,
  authSessionAlerts: false,
  authInvalidateSessions: false,
  authDenyFreeEmail: false,
  authDenyAliasedEmail: false,
  authDenyDisposableEmail: false,
  authDenyCorporateEmail: false,
  authDenyRealtimeGuests: false,
  authAccountDevices: true,
  authPasskey: DEFAULT_PASSKEY_POLICY,
  authMockNumbers: [],
  membershipsPrivacy: {
    userName: true,
    userEmail: true,
    mfa: true,
    userId: true,
    userPhone: true,
  },
  mfaFactors: null,
}

function policyById(
  policies: ProjectPolicy[] | undefined,
  id:
    | ProjectPolicyId
    | (typeof AuthEmailPolicyId)[keyof typeof AuthEmailPolicyId]
    | typeof AuthAccountDevicesPolicyId,
): ProjectPolicy | undefined {
  return policies?.find((p) => p.$id === id)
}

function parsePolicyEnabled(
  policy: ProjectPolicy | undefined,
  defaultWhenMissing = false,
): boolean {
  if (!policy || !('enabled' in policy)) return defaultWhenMissing
  return (policy as { enabled?: boolean }).enabled ?? defaultWhenMissing
}

/** Policies with `total`: API null/0 = disabled or unlimited; UI uses 0. */
function parsePolicyCountLimit(
  policy: ProjectPolicy | undefined,
  defaultWhenMissing: number,
): number {
  if (!policy || !('total' in policy)) return defaultWhenMissing
  const total = (policy as { total: number | null }).total
  if (total == null || total === 0) return 0
  return total
}

function parsePasswordStrengthPolicy(
  policy: ProjectPolicy | undefined,
): PasswordStrengthPolicy {
  if (!policy || !('min' in policy)) {
    return DEFAULT_PASSWORD_STRENGTH_POLICY
  }
  const strength = policy as Models.PolicyPasswordStrength
  return {
    min: strength.min ?? DEFAULT_PASSWORD_STRENGTH_POLICY.min,
    uppercase: strength.uppercase ?? false,
    lowercase: strength.lowercase ?? false,
    number: strength.number ?? false,
    symbols: strength.symbols ?? false,
  }
}

export function parseProjectAuthSecurity(
  policies: ProjectPolicy[] | undefined,
  mockNumbers: Models.MockNumber[] | undefined,
): ProjectAuthSecuritySnapshot {
  const userLimit = policyById(policies, ProjectPolicyId.Userlimit)
  const sessionDuration = policyById(policies, ProjectPolicyId.Sessionduration)
  const sessionLimit = policyById(policies, ProjectPolicyId.Sessionlimit)
  const passwordHistory = policyById(policies, ProjectPolicyId.Passwordhistory)
  const passwordStrength = policyById(
    policies,
    ProjectPolicyId.Passwordstrength,
  )
  const passwordDictionary = policyById(
    policies,
    ProjectPolicyId.Passworddictionary,
  )
  const passwordPersonalData = policyById(
    policies,
    ProjectPolicyId.Passwordpersonaldata,
  )
  const passwordPwned = policyById(policies, ProjectPolicyId.Passwordpwned)
  const passwordRotation = policyById(
    policies,
    ProjectPolicyId.Passwordrotation,
  )
  const sessionAlert = policyById(policies, ProjectPolicyId.Sessionalert)
  const sessionInvalidation = policyById(
    policies,
    ProjectPolicyId.Sessioninvalidation,
  )
  const membershipPrivacy = policyById(
    policies,
    ProjectPolicyId.Membershipprivacy,
  )
  const mfaFactors = policyById(policies, ProjectPolicyId.Mfafactors)
  const denyFreeEmail = policyById(policies, AuthEmailPolicyId.DenyFreeEmail)
  const denyAliasedEmail = policyById(
    policies,
    AuthEmailPolicyId.DenyAliasedEmail,
  )
  const denyDisposableEmail = policyById(
    policies,
    AuthEmailPolicyId.DenyDisposableEmail,
  )
  const denyCorporateEmail = policyById(
    policies,
    AuthEmailPolicyId.DenyCorporateEmail,
  )
  const denyRealtimeGuests = policyById(
    policies,
    ProjectPolicyId.Denyrealtimeguests,
  )
  const accountDevices = policyById(policies, AuthAccountDevicesPolicyId)
  const passkey = policyById(policies, ProjectPolicyId.Passkey) as
    | Models.PolicyPasskey
    | undefined

  return {
    authLimit: parsePolicyCountLimit(userLimit, 0),
    authDuration:
      sessionDuration && 'duration' in sessionDuration
        ? (sessionDuration.duration ?? 0)
        : 0,
    authSessionsLimit: parsePolicyCountLimit(sessionLimit, 10),
    authPasswordHistory: parsePolicyCountLimit(passwordHistory, 0),
    authPasswordStrength: parsePasswordStrengthPolicy(passwordStrength),
    authPasswordDictionary:
      passwordDictionary && 'enabled' in passwordDictionary
        ? (passwordDictionary.enabled ?? false)
        : false,
    authPersonalDataCheck:
      passwordPersonalData && 'enabled' in passwordPersonalData
        ? (passwordPersonalData.enabled ?? false)
        : false,
    // `sessions` only exists on the pwned policy, so it doubles as the type guard.
    authPasswordPwned:
      passwordPwned && 'sessions' in passwordPwned
        ? {
            enabled: passwordPwned.enabled ?? true,
            sessions: passwordPwned.sessions ?? false,
            users: passwordPwned.users ?? false,
          }
        : null,
    authPasswordRotation:
      passwordRotation && 'maxAge' in passwordRotation
        ? {
            enabled: passwordRotation.enabled,
            maxAge: passwordRotation.maxAge,
          }
        : null,
    authSessionAlerts:
      sessionAlert && 'enabled' in sessionAlert
        ? (sessionAlert.enabled ?? false)
        : false,
    authInvalidateSessions:
      sessionInvalidation && 'enabled' in sessionInvalidation
        ? (sessionInvalidation.enabled ?? false)
        : false,
    authDenyFreeEmail: parsePolicyEnabled(denyFreeEmail, false),
    authDenyAliasedEmail: parsePolicyEnabled(denyAliasedEmail, false),
    authDenyDisposableEmail: parsePolicyEnabled(denyDisposableEmail, false),
    authDenyCorporateEmail: parsePolicyEnabled(denyCorporateEmail, false),
    authDenyRealtimeGuests: parsePolicyEnabled(denyRealtimeGuests, false),
    authAccountDevices: parsePolicyEnabled(accountDevices, true),
    authPasskey: parsePasskeyPolicy(passkey),
    authMockNumbers: (mockNumbers ?? []).map((n) => ({
      phone: n.number,
      otp: n.otp,
    })),
    mfaFactors:
      mfaFactors && 'totp' in mfaFactors
        ? {
            totp: mfaFactors.totp ?? true,
            email: mfaFactors.email ?? true,
            phone: mfaFactors.phone ?? true,
            custom: mfaFactors.custom ?? false,
          }
        : null,
    membershipsPrivacy: {
      userName:
        membershipPrivacy && 'userName' in membershipPrivacy
          ? (membershipPrivacy.userName ?? true)
          : true,
      userEmail:
        membershipPrivacy && 'userEmail' in membershipPrivacy
          ? (membershipPrivacy.userEmail ?? true)
          : true,
      mfa:
        membershipPrivacy && 'userMFA' in membershipPrivacy
          ? (membershipPrivacy.userMFA ?? true)
          : true,
      userId:
        membershipPrivacy && 'userId' in membershipPrivacy
          ? (membershipPrivacy.userId ?? true)
          : true,
      userPhone:
        membershipPrivacy && 'userPhone' in membershipPrivacy
          ? (membershipPrivacy.userPhone ?? true)
          : true,
    },
  }
}

export async function fetchProjectAuthSecurity(
  projectId: string,
  region?: string,
): Promise<ProjectAuthSecuritySnapshot> {
  const projectSdk = sdk.forProject(projectId, region)
  const [policiesRes, mockRes] = await Promise.all([
    projectSdk.project.listPolicies({ total: true }).catch(() => null),
    projectSdk.project.listMockPhones({ total: true }).catch(() => null),
  ])
  return parseProjectAuthSecurity(policiesRes?.policies, mockRes?.mockNumbers)
}

/**
 * Query options for auth security settings (policies + mock phones).
 * Prefetch in auth security/policies route loaders so tabs render without a loading flash.
 */
export function projectAuthSecurityQueryOptions(
  projectId: string | null | undefined,
  region?: string,
) {
  return queryOptions({
    queryKey: ['project-auth-security', projectId],
    queryFn: () => fetchProjectAuthSecurity(projectId!, region),
    enabled: !!projectId,
    staleTime: 5 * 60 * 1000,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/** Fetch a project via the project-scoped API (replaces console `projects.get`). */
export async function fetchProjectById(
  projectId: string,
): Promise<Models.Project> {
  if (!projectId) {
    throw new Error('Project ID is required')
  }

  try {
    const response = await sdk.forProject(projectId).project.get()
    if (response?.region) {
      setProjectRegion(projectId, response.region)
    }
    registerProjectStatus(response)
    return response
  } catch (error) {
    const { fetchOrganizations } = await import(
      '@/lib/react-query/hooks/organizations'
    )
    const orgs = await fetchOrganizations().catch(() => ({
      teams: [] as Array<{ $id: string }>,
    }))
    let stub: Models.Project | undefined
    for (const org of orgs.teams ?? []) {
      try {
        const list = await listConsoleProjects({
          organizationId: org.$id,
          queries: [
            Query.equal('teamId', org.$id),
            Query.equal('$id', projectId),
            Query.limit(1),
          ],
          total: false,
        })
        stub = list.projects?.[0]
        if (stub) break
      } catch {
        // Try the next organization.
      }
    }
    if (!stub) {
      throw error
    }
    if (stub.region) {
      setProjectRegion(projectId, stub.region)
    }
    const response = await sdk.forProject(projectId, stub.region).project.get()
    if (response?.region) {
      setProjectRegion(projectId, response.region)
    }
    registerProjectStatus(response)
    return response
  }
}

export function authMethodsRecordFromProject(
  project: Models.Project | null | undefined,
): Record<ProjectAuthMethodId, boolean> {
  const defaults: Record<ProjectAuthMethodId, boolean> = {
    [ProjectAuthMethodId.Emailpassword]: false,
    [ProjectAuthMethodId.Phone]: false,
    [ProjectAuthMethodId.Magicurl]: false,
    [ProjectAuthMethodId.Emailotp]: false,
    [ProjectAuthMethodId.Anonymous]: false,
    [ProjectAuthMethodId.Invites]: false,
    [ProjectAuthMethodId.Jwt]: false,
    // Response formats before 2.4.0 omit passkey from authMethods
    [ProjectAuthMethodId.Passkey]: false,
    // Response formats before 2.8.0 omit ldap from authMethods; ldapEnabled carries its flag
    [ProjectAuthMethodId.Ldap]: Boolean(project?.ldapEnabled),
    // Servers before 2.9.0 have no QR code sign-in
    [ProjectAuthMethodId.Qr]: false,
  }
  if (!project?.authMethods?.length) {
    return defaults
  }
  for (const method of project.authMethods) {
    defaults[method.$id] = method.enabled
  }
  return defaults
}

export function servicesRecordFromProject(
  project: Models.Project | null | undefined,
  serviceIds: readonly string[],
): Record<string, boolean> {
  return Object.fromEntries(
    serviceIds.map((id) => {
      const entry = project?.services?.find((s) => s.$id === id)
      return [id, entry?.enabled ?? true]
    }),
  )
}

export function protocolsRecordFromProject(
  project: Models.Project | null | undefined,
): Record<ProjectProtocolId, boolean> {
  const defaults: Record<ProjectProtocolId, boolean> = {
    [ProjectProtocolId.Rest]: true,
    [ProjectProtocolId.Graphql]: true,
    [ProjectProtocolId.Websocket]: true,
  }
  if (!project?.protocols?.length) {
    return defaults
  }
  for (const protocol of project.protocols) {
    defaults[protocol.$id] = protocol.enabled
  }
  return defaults
}

export function patchProjectServicesInCache(
  project: Models.Project,
  serviceId: string,
  enabled: boolean,
): Models.Project {
  const services = [...(project.services ?? [])]
  const idx = services.findIndex((s) => s.$id === serviceId)
  const entry = {
    $id: serviceId as ProjectServiceId,
    enabled,
  }
  if (idx >= 0) {
    services[idx] = entry
  } else {
    services.push(entry)
  }
  return { ...project, services }
}

export function patchProjectProtocolsInCache(
  project: Models.Project,
  protocolId: ProjectProtocolId,
  enabled: boolean,
): Models.Project {
  const protocols = [...(project.protocols ?? [])]
  const idx = protocols.findIndex((p) => p.$id === protocolId)
  const entry = { $id: protocolId, enabled }
  if (idx >= 0) {
    protocols[idx] = entry
  } else {
    protocols.push(entry)
  }
  return { ...project, protocols }
}

export { DEFAULT_AUTH_SECURITY }

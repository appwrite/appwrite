import { useState, useEffect, useMemo, useRef } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { toast } from 'sonner'
import { ProjectAuthMethodId, type Models } from '@appwrite.io/console'
import {
  projectQueryOptions,
  useConsoleVariables,
  usePlatforms,
  useUpdateAuthMethod,
} from '@/lib/react-query/hooks'
import { authMethodsRecordFromProject } from '@/lib/project-settings'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import {
  Fingerprint,
  Loader2,
  Mail,
  Key,
  Smartphone,
  UserPlus,
  Lock,
  Network,
  QrCode,
  Settings,
  type LucideIcon,
} from 'lucide-react'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { RESOURCE_CARD_GRID_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { MockPhoneNumbersCard, useAuthSecuritySnapshot } from './Security'
import { EnablePasskeys } from './EnablePasskeys'
import { SecurityActionsCard } from './_components/SecurityActionsCard'

interface AuthSettingsProps {
  projectId: string
}

type AuthMethodPolicy = {
  to:
    | '/projects/$projectId/auth/policies/passwords'
    | '/projects/$projectId/auth/policies/emails'
    | '/projects/$projectId/auth/policies/memberships'
    | '/projects/$projectId/auth/policies/passkeys'
    | '/projects/$projectId/settings/identity-servers/ldap'
  label: string
}

export const AUTH_METHODS: ReadonlyArray<{
  key: ProjectAuthMethodId
  label: string
  icon: LucideIcon
  policy?: AuthMethodPolicy
}> = [
  {
    key: ProjectAuthMethodId.Emailpassword,
    label: 'Email/Password',
    icon: Mail,
    policy: {
      to: '/projects/$projectId/auth/policies/passwords',
      label: 'Password policies',
    },
  },
  {
    key: ProjectAuthMethodId.Phone,
    label: 'Phone',
    icon: Smartphone,
  },
  {
    key: ProjectAuthMethodId.Magicurl,
    label: 'Magic URL',
    icon: Key,
    policy: {
      to: '/projects/$projectId/auth/policies/emails',
      label: 'Email policies',
    },
  },
  {
    key: ProjectAuthMethodId.Emailotp,
    label: 'Email OTP',
    icon: Mail,
    policy: {
      to: '/projects/$projectId/auth/policies/emails',
      label: 'Email policies',
    },
  },
  {
    key: ProjectAuthMethodId.Anonymous,
    label: 'Anonymous',
    icon: UserPlus,
  },
  {
    key: ProjectAuthMethodId.Invites,
    label: 'Team Invites',
    icon: UserPlus,
    policy: {
      to: '/projects/$projectId/auth/policies/memberships',
      label: 'Membership policies',
    },
  },
  {
    key: ProjectAuthMethodId.Jwt,
    label: 'JWT',
    icon: Lock,
  },
  {
    key: ProjectAuthMethodId.Passkey,
    label: 'Passkey',
    icon: Fingerprint,
    policy: {
      to: '/projects/$projectId/auth/policies/passkeys',
      label: 'Passkey policies',
    },
  },
  {
    key: ProjectAuthMethodId.Qr,
    label: 'QR code',
    icon: QrCode,
  },
  {
    key: ProjectAuthMethodId.Ldap,
    label: 'LDAP',
    icon: Network,
    policy: {
      to: '/projects/$projectId/settings/identity-servers/ldap',
      label: 'Identity servers',
    },
  },
]

/** The auth methods to show: a server without QR code sign-in does not list it. */
export function availableAuthMethods(
  project: Models.Project | null | undefined,
) {
  return AUTH_METHODS.filter(
    (method) =>
      method.key !== ProjectAuthMethodId.Qr ||
      project?.authMethods?.some(({ $id }) => $id === method.key),
  )
}

export function AuthSettings({ projectId }: AuthSettingsProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const { data: projectData } = useQuery(projectQueryOptions(projectId))
  const security = useAuthSecuritySnapshot(projectId)
  const { isCloud } = useConsoleProfile()
  const mockNumbers = security.authMockNumbers ?? []
  const { platforms } = usePlatforms(projectId)
  const { sitesDomain, functionsDomain } = useConsoleVariables(
    projectData?.region,
  )
  const availableMethods = availableAuthMethods(projectData).filter(
    // LDAP is an Appwrite Cloud feature.
    (method) => isCloud || method.key !== ProjectAuthMethodId.Ldap,
  )
  const passkeyReady = security.authPasskey.origins.length > 0
  // Enabling LDAP needs a directory to sign in against.
  const ldapConfigured = Boolean(
    projectData?.ldapHosts?.length && projectData?.ldapBaseDn,
  )
  const [passkeySetupOpen, setPasskeySetupOpen] = useState(false)

  const [optimisticAuthMethods, setOptimisticAuthMethods] = useState<
    Record<string, boolean>
  >({})
  const [updatingAuthMethods, setUpdatingAuthMethods] = useState<Set<string>>(
    new Set(),
  )
  const lastSubmittedAuthMethods = useRef<Record<string, boolean>>({})

  const baseAuthMethods = useMemo(
    () => authMethodsRecordFromProject(projectData),
    [projectData],
  )

  useEffect(() => {
    Object.keys(lastSubmittedAuthMethods.current).forEach((method) => {
      const expectedValue = lastSubmittedAuthMethods.current[method]
      const serverValue = baseAuthMethods[method as ProjectAuthMethodId]

      if (serverValue === expectedValue) {
        setOptimisticAuthMethods((prev) => {
          const next = { ...prev }
          delete next[method]
          return next
        })
        setUpdatingAuthMethods((prev) => {
          const next = new Set(prev)
          next.delete(method)
          return next
        })
        delete lastSubmittedAuthMethods.current[method]
      }
    })
  }, [baseAuthMethods])

  const authMethods = useMemo(() => {
    return { ...baseAuthMethods, ...optimisticAuthMethods }
  }, [baseAuthMethods, optimisticAuthMethods])

  const updateAuthMethodMutation = useUpdateAuthMethod(projectId)

  const handleAuthMethodToggle = (
    method: ProjectAuthMethodId,
    checked: boolean,
  ) => {
    setOptimisticAuthMethods((prev) => ({ ...prev, [method]: checked }))
    setUpdatingAuthMethods((prev) => new Set(prev).add(method))
    lastSubmittedAuthMethods.current[method] = checked

    updateAuthMethodMutation.mutate(
      { method, status: checked },
      {
        onSuccess: () => {
          const methodLabel =
            AUTH_METHODS.find((m) => m.key === method)?.label || method
          toast.success(
            `${t('Authentication method updated:')} ${t(methodLabel)}`,
          )
          queryClient.invalidateQueries({ queryKey: ['project', projectId] })
        },
        onError: (error: Error) => {
          toast.error(
            error.message || t('Failed to update authentication method'),
          )
          setOptimisticAuthMethods((prev) => {
            const next = { ...prev }
            delete next[method]
            return next
          })
          setUpdatingAuthMethods((prev) => {
            const next = new Set(prev)
            next.delete(method)
            return next
          })
          delete lastSubmittedAuthMethods.current[method]
        },
      },
    )
  }

  return (
    <div className="space-y-6">
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Auth methods')}
          </h3>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <p className="text-[13px] text-muted-foreground mb-4">
            {t('Enable the authentication methods you wish to use.')}
          </p>
          <div className={RESOURCE_CARD_GRID_CLASSNAME}>
            {availableMethods.map((method) => {
              const Icon = method.icon
              const isUpdating = updatingAuthMethods.has(method.key)
              const enabled = authMethods[method.key] ?? false
              // Passkeys fail closed without a relying party, so turning them on
              // asks for the domain first.
              const needsPasskeySetup =
                method.key === ProjectAuthMethodId.Passkey && !passkeyReady
              const needsLdapSetup =
                method.key === ProjectAuthMethodId.Ldap &&
                !enabled &&
                !ldapConfigured

              return (
                <div
                  key={method.key}
                  className={cn(
                    'min-w-0 rounded-lg border border-border bg-card/50 p-4 transition-colors',
                    isUpdating && 'opacity-75',
                    !isUpdating && 'hover:bg-card',
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0 flex-1">
                      <Icon className="h-4 w-4 shrink-0 text-muted-foreground" />
                      <Label
                        htmlFor={method.key}
                        className="text-[13px] font-medium text-foreground cursor-pointer shrink-0"
                      >
                        {t(method.label)}
                      </Label>
                      {method.policy && (
                        <TooltipProvider>
                          <Tooltip>
                            <TooltipTrigger asChild>
                              <Link
                                to={method.policy.to}
                                params={{ projectId }}
                                aria-label={t(method.policy.label)}
                                className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:text-foreground"
                              >
                                <Settings className="h-3.5 w-3.5" />
                              </Link>
                            </TooltipTrigger>
                            <TooltipContent>
                              <p className="text-xs">
                                {t(method.policy.label)}
                              </p>
                            </TooltipContent>
                          </Tooltip>
                        </TooltipProvider>
                      )}
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      {isUpdating && (
                        <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />
                      )}
                      {needsLdapSetup ? (
                        <TooltipProvider>
                          <Tooltip>
                            <TooltipTrigger asChild>
                              <span className="inline-flex">
                                <Switch
                                  id={method.key}
                                  checked={false}
                                  disabled
                                />
                              </span>
                            </TooltipTrigger>
                            <TooltipContent className="max-w-xs">
                              <p className="text-xs">
                                {t(
                                  'Add at least one host and a base DN under Settings > Identity servers to enable LDAP sign-in.',
                                )}
                              </p>
                            </TooltipContent>
                          </Tooltip>
                        </TooltipProvider>
                      ) : (
                        <Switch
                          id={method.key}
                          checked={enabled}
                          onCheckedChange={(checked) =>
                            checked && needsPasskeySetup
                              ? setPasskeySetupOpen(true)
                              : handleAuthMethodToggle(method.key, checked)
                          }
                          disabled={isUpdating}
                        />
                      )}
                    </div>
                  </div>
                </div>
              )
            })}
          </div>
        </div>
      </div>

      <MockPhoneNumbersCard
        projectId={projectId}
        currentNumbers={mockNumbers}
      />

      <SecurityActionsCard projectId={projectId} />

      <EnablePasskeys
        projectId={projectId}
        open={passkeySetupOpen}
        onOpenChange={setPasskeySetupOpen}
        policy={security.authPasskey}
        platforms={platforms}
        sharedDomains={[sitesDomain, functionsDomain].filter(
          (domain): domain is string => Boolean(domain),
        )}
        onEnable={() =>
          handleAuthMethodToggle(ProjectAuthMethodId.Passkey, true)
        }
      />
    </div>
  )
}

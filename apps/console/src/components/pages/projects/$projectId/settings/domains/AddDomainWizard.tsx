/**
 * Add API Domain Wizard
 *
 * Full-screen wizard for adding an API domain (Settings > Domains).
 */

import { useState } from 'react'
import { useParams, useNavigate } from '@tanstack/react-router'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Button } from '@/components/ui/button'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import {
  VerifyDomainContent,
  dnsPendingVerificationError,
  domainVerificationError,
  type DomainVerificationError,
} from './VerifyDomainContent'
import { ClaimDomainContent } from './ClaimDomainContent'
import {
  useCreateDomain,
  useProject,
  useProjectDomain,
  useVerifyDomain,
  useDeleteDomain,
  useDeleteOrganizationDomain,
} from '@/lib/react-query/hooks'
import {
  DomainPlanLimitNotice,
  useNewApexPlanLimit,
} from '@/components/pages/projects/$projectId/shared/NewApexPlanLimit'
import {
  domainFieldError,
  ensureApexDomainInOrganization,
  isApexDomainInUse,
  getDomainClaimReason,
  type DomainClaimReason,
  isOrganizationDomainClaimError,
  isValidDomain,
} from '@/lib/utils/proxy-domains'
import { toast } from 'sonner'
import {
  getAppwriteErrorInfo,
  getErrorMessage,
} from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import type { Models } from '@appwrite.io/console'

export function AddDomainWizard({
  initialDomain,
}: {
  initialDomain?: string
} = {}) {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const navigate = useNavigate()
  const { project } = useProject(projectId)
  const region = project?.region
  const [domain, setDomain] = useState(initialDomain ?? '')
  const { blocked: apexPlanBlocked, limit: domainsLimit } = useNewApexPlanLimit(
    project?.teamId,
    domain,
    region,
  )

  const createMutation = useCreateDomain(projectId, region)
  const verifyMutation = useVerifyDomain(projectId, region)
  const deleteMutation = useDeleteDomain(projectId, region)
  const deleteApexMutation = useDeleteOrganizationDomain(project?.teamId)

  const [domainTouched, setDomainTouched] = useState(false)
  // The server's reason the last add failed, such as a domain that exists already
  const [submitError, setSubmitError] = useState('')
  const domainError = domainFieldError(domain, domainTouched, t) || submitError
  const [rule, setRule] = useState<Models.ProxyRule | null>(null)
  // Organization apexes this wizard registered, removed again on Change
  const [createdApexes, setCreatedApexes] = useState<Models.Domain[]>([])
  // Set once Change deletes the rule, so cleanup can be retried
  const [ruleDeleted, setRuleDeleted] = useState(false)
  const [removing, setRemoving] = useState(false)
  // A verify, failed or not, saves the checked records on the stored rule.
  const { rule: liveRule } = useProjectDomain(projectId, region, rule?.$id)
  // Set while the create waits for the domain's ownership TXT record
  const [claimDomain, setClaimDomain] = useState<string | null>(null)
  const [claimReason, setClaimReason] = useState<DomainClaimReason>('pointed')
  const [claimMessage, setClaimMessage] = useState('')
  const [registering, setRegistering] = useState(false)
  const [verificationError, setVerificationError] =
    useState<DomainVerificationError | null>(null)

  const fallbackPath = `/projects/${projectId}/settings/domains`
  const isPending =
    registering ||
    removing ||
    createMutation.isPending ||
    verifyMutation.isPending ||
    deleteMutation.isPending ||
    deleteApexMutation.isPending

  const createRule = async (d: string) => {
    const created = await createMutation.mutateAsync(d)
    setClaimDomain(null)
    if (created.status === 'verified') {
      toast.success(t('Domain verified successfully'))
      navigate({
        to: '/projects/$projectId/settings/domains',
        params: { projectId: projectId! },
      })
    } else if (created.status === 'verifying') {
      toast.success(t('Verification in progress'))
      navigate({
        to: '/projects/$projectId/settings/domains',
        params: { projectId: projectId! },
      })
    } else {
      setRule(created)
      setRuleDeleted(false)
    }
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    if (isPending) return
    setDomainTouched(true)
    if (!isValidDomain(domain)) return
    const d = domain.trim().toLowerCase()
    if (apexPlanBlocked) return

    setRegistering(true)
    try {
      if (project?.teamId) {
        const created = await ensureApexDomainInOrganization(
          project.teamId,
          d,
          { region: project.region },
        )
        if (created) setCreatedApexes((prev) => [...prev, created])
      }
    } catch (err: unknown) {
      if (isOrganizationDomainClaimError(err)) {
        setClaimReason('apex')
        setClaimMessage(getAppwriteErrorInfo(err).message ?? '')
        setClaimDomain(d)
        return
      }
      const e = err as { type?: string }
      if (e?.type !== 'domain_already_exists') {
        const message = getErrorMessage(err, 'Failed to register domain')
        setSubmitError(message)
        toast.error(message)
        return
      }
    } finally {
      setRegistering(false)
    }

    try {
      await createRule(d)
    } catch (err) {
      const reason = getDomainClaimReason(err)
      if (reason) {
        setClaimReason(reason)
        setClaimDomain(d)
        return
      }
      const message = getErrorMessage(err, 'Failed to add domain')
      setSubmitError(message)
      toast.error(message)
    }
  }

  const handleClaim = async () => {
    if (!claimDomain) return
    setVerificationError(null)
    setRegistering(true)
    try {
      if (claimReason === 'apex') {
        await ensureApexDomainInOrganization(
          project?.teamId ?? '',
          claimDomain,
          { region: project?.region },
        )
      }
      await createRule(claimDomain)
    } catch (err) {
      const reason = getDomainClaimReason(err)
      // The apex moved, and the rule asks for a record of its own.
      if (claimReason === 'apex' && reason && reason !== 'apex') {
        setClaimReason(reason)
        return
      }
      setVerificationError(domainVerificationError(t, err))
    } finally {
      setRegistering(false)
    }
  }

  const handleVerify = async () => {
    if (!rule) return
    setVerificationError(null)
    try {
      const updated = await verifyMutation.mutateAsync(rule.$id)
      if (updated.status === 'verified') {
        toast.success(t('Domain verified successfully'))
        navigate({
          to: '/projects/$projectId/settings/domains',
          params: { projectId: projectId! },
        })
      } else if (updated.status === 'unverified') {
        setVerificationError(dnsPendingVerificationError(t))
      } else {
        toast.success(t('Verification in progress'))
        navigate({
          to: '/projects/$projectId/settings/domains',
          params: { projectId: projectId! },
        })
      }
    } catch (err) {
      setVerificationError(domainVerificationError(t, err))
    }
  }

  const handleChange = async () => {
    if (!rule) return
    setVerificationError(null)
    setRemoving(true)
    try {
      if (!ruleDeleted) {
        await deleteMutation.mutateAsync(rule.$id)
        setRuleDeleted(true)
      }
      // Includes apexes of earlier attempts whose rule create failed; stay
      // on this step until cleanup succeeds so a failure can be retried.
      for (const apex of createdApexes) {
        // Still in use: keep it tracked so a later Change (once the last
        // rule on it is gone) can still free the slot.
        if (await isApexDomainInUse(projectId!, region, apex.domain)) {
          continue
        }
        try {
          await deleteApexMutation.mutateAsync(apex.$id)
        } catch (error) {
          // Already gone (lost response): treat as cleaned up.
          if (!(
            error instanceof Error &&
            'code' in error &&
            error.code === 404
          )) {
            throw error
          }
        }
        setCreatedApexes((prev) => prev.filter((d) => d.$id !== apex.$id))
      }
      setRule(null)
      setRuleDeleted(false)
    } catch {
      toast.error(t('Failed to remove domain'))
    } finally {
      setRemoving(false)
    }
  }

  // Step 2: Verify (rule created, needs DNS verification)
  if (rule) {
    return (
      <WizardLayout
        title={t('Verify domain')}
        fallbackPath={fallbackPath}
        fullscreen
        useSidebar={false}
        maxWidth="max-w-4xl"
        footer={
          <div className="flex gap-2 justify-end w-full">
            <Button
              variant="outline"
              onClick={handleChange}
              disabled={isPending}
            >
              {t('Change')}
            </Button>
            <Button onClick={handleVerify} disabled={isPending || ruleDeleted}>
              {t('Verify')}
            </Button>
          </div>
        }
      >
        <VerifyDomainContent
          rule={liveRule ?? rule}
          region={region}
          verificationError={verificationError}
        />
      </WizardLayout>
    )
  }

  // Ownership claim
  if (claimDomain) {
    return (
      <WizardLayout
        title={t('Verify domain ownership')}
        fallbackPath={fallbackPath}
        fullscreen
        useSidebar={false}
        maxWidth="max-w-4xl"
        footer={
          <div className="flex gap-2 justify-end w-full">
            <Button
              variant="outline"
              onClick={() => {
                setClaimDomain(null)
                setVerificationError(null)
              }}
              disabled={isPending}
            >
              {t('Back')}
            </Button>
            <Button onClick={handleClaim} disabled={isPending}>
              {t('Verify')}
            </Button>
          </div>
        }
      >
        <ClaimDomainContent
          domain={claimDomain}
          reason={claimReason}
          projectId={projectId!}
          organizationId={project?.teamId}
          message={claimMessage}
          verificationError={verificationError}
        />
      </WizardLayout>
    )
  }

  // Step 1: Configure domain
  return (
    <WizardLayout
      title={t('Add API domain')}
      fallbackPath={fallbackPath}
      fullscreen
      useSidebar={false}
      maxWidth="max-w-4xl"
      footer={
        <div className="flex gap-2 justify-end w-full">
          <Button
            variant="outline"
            onClick={() =>
              navigate({
                to: '/projects/$projectId/settings/domains',
                params: { projectId: projectId! },
              })
            }
            disabled={isPending}
          >
            {t('Cancel')}
          </Button>
          <Button
            onClick={handleSubmit}
            disabled={isPending || !isValidDomain(domain) || apexPlanBlocked}
          >
            {t('Add')}
          </Button>
        </div>
      }
    >
      <form onSubmit={handleSubmit} className="space-y-6">
        <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
          <div className="px-6 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Domain')}
            </h3>
          </div>
          <div className="border-t border-border" />
          <div className="px-6 py-4">
            <Label htmlFor="domain" className="text-[12px] font-medium">
              {t('Domain name')}
            </Label>
            <Input
              id="domain"
              placeholder="api.example.com"
              value={domain}
              onChange={(e) => {
                setDomain(e.target.value)
                setSubmitError('')
              }}
              onBlur={() => setDomainTouched(true)}
              aria-invalid={domainError ? true : undefined}
              className="font-mono mt-1.5"
              autoFocus
              disabled={createMutation.isPending}
            />
            {domainError ? (
              <p className="text-[11px] text-destructive mt-1">{domainError}</p>
            ) : null}
            {apexPlanBlocked ? (
              <DomainPlanLimitNotice
                orgId={project?.teamId}
                limit={domainsLimit}
              />
            ) : null}
          </div>
        </div>
      </form>
    </WizardLayout>
  )
}

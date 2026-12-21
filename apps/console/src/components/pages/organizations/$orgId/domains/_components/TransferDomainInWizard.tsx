import { TransferDnsChoice } from './DnsReview'
import type { DnsChoice } from '@/lib/domains/dns-plan'
import { isPendingDomainTransferStatus } from '@/lib/domains/transfer-status'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Eye, EyeOff } from 'lucide-react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useNavigate, useParams } from '@tanstack/react-router'
import { DomainPurchaseStatus, Query } from '@appwrite.io/console'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { PaymentMethodDropdown } from '@/components/pages/organizations/$orgId/billing/change-plan/PaymentMethodDropdown'
import { PaymentModal } from '@/components/pages/organizations/$orgId/billing/Payment'
import { useOrganizationById, usePaymentMethods } from '@/lib/react-query/hooks'
import {
  createDomainTransferIn,
  domainTransferPriceQueryOptions,
  finalizeDomainTransferIn,
  organizationDomainsQueryOptions,
} from '@/lib/react-query/hooks/domains'
import {
  domainFieldError,
  getApexDomain,
  isValidDomain,
} from '@/lib/utils/proxy-domains'
import { confirmPayment } from '@/lib/utils/stripe'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { toast } from 'sonner'
import type { TransferInSearch } from '@/routes/_public/organizations.$orgId.domains.transfer-in'
import { TransferDomainInSummary } from './TransferDomainInSummary'
import { UpgradePlanLink } from '@/components/global/shared/UpgradePlanLink'
import { useOrganizationDomainsPlanLimit } from './useOrganizationDomainsPlanLimit'
import { useT } from '@/lib/i18n/translate'

const PRICE_DEBOUNCE_MS = 500

export function TransferDomainInWizard({
  search,
}: {
  search: TransferInSearch
}) {
  const t = useT()
  const { orgId } = useParams({ strict: false })
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { organization } = useOrganizationById(orgId)
  const { paymentMethods } = usePaymentMethods()
  const { isAtLimit: isDomainLimitReached, limit: domainsLimit } =
    useOrganizationDomainsPlanLimit(orgId)

  const [domainInput, setDomainInput] = useState('')
  const [authCode, setAuthCode] = useState('')
  const [authCodeRevealed, setAuthCodeRevealed] = useState(false)
  const [paymentMethodId, setPaymentMethodId] = useState('')
  const [paymentModalOpen, setPaymentModalOpen] = useState(false)
  const [debouncedPriceDomain, setDebouncedPriceDomain] = useState('')
  const paymentReturnHandled = useRef(false)

  const fallbackPath = `/organizations/${orgId}/domains/`

  useEffect(() => {
    const raw = domainInput.trim().toLowerCase()
    const timer = setTimeout(
      () => setDebouncedPriceDomain(raw),
      PRICE_DEBOUNCE_MS,
    )
    return () => clearTimeout(timer)
  }, [domainInput])

  const normalizedDomain = domainInput.trim().toLowerCase()
  const isDomainValid = isValidDomain(normalizedDomain)
  const apexDomain = isDomainValid ? getApexDomain(normalizedDomain) : null

  const existingDomainQuery = useQuery({
    ...organizationDomainsQueryOptions(
      orgId,
      0,
      1,
      undefined,
      apexDomain ? [Query.equal('domain', apexDomain)] : undefined,
    ),
    enabled: !!orgId && !!apexDomain,
  })
  const existing = existingDomainQuery.data?.domains.find(
    (d) => d.domain === normalizedDomain,
  )
  const isAlreadyInOrganization =
    existing?.registrar === 'appwrite' ||
    isPendingDomainTransferStatus(existing?.transferStatus)
  const atLimit = isDomainLimitReached && !existing
  const [approval, setApproval] = useState<{
    domain: string
    choice: DnsChoice
  } | null>(null)
  const dnsChoice =
    approval?.domain === normalizedDomain ? approval.choice : null
  // The list keeps the previous domain's result while the new one loads.
  const isCheckingOrganization =
    !!apexDomain &&
    (existingDomainQuery.isPending || existingDomainQuery.isPlaceholderData)

  const priceQuery = useQuery(
    domainTransferPriceQueryOptions(
      isValidDomain(debouncedPriceDomain) &&
        !isAlreadyInOrganization &&
        !isCheckingOrganization
        ? debouncedPriceDomain
        : '',
    ),
  )

  const canQuoteDomain =
    isDomainValid &&
    !isAlreadyInOrganization &&
    domainTransferPriceQueryOptions(normalizedDomain).enabled === true
  const isQuoteCurrent =
    normalizedDomain === debouncedPriceDomain &&
    priceQuery.data?.domain === normalizedDomain
  const hasTransferQuote =
    canQuoteDomain &&
    isQuoteCurrent &&
    priceQuery.isSuccess &&
    !priceQuery.isFetching &&
    priceQuery.data.price != null &&
    Number.isFinite(priceQuery.data.price) &&
    priceQuery.data.price > 0
  const isQuoteMissing =
    canQuoteDomain &&
    normalizedDomain === debouncedPriceDomain &&
    !isCheckingOrganization &&
    !priceQuery.isFetching &&
    (priceQuery.isError || (isQuoteCurrent && !hasTransferQuote))
  const domainError =
    normalizedDomain === debouncedPriceDomain
      ? domainFieldError(domainInput, false, t)
      : null

  useEffect(() => {
    if (!organization) return
    const pm =
      organization.paymentMethodId || organization.backupPaymentMethodId
    if (pm) {
      setPaymentMethodId((id) => id || pm)
    }
  }, [organization])

  useEffect(() => {
    if (
      search.payment !== 'transfer_in' ||
      !search.invoiceId ||
      !orgId ||
      paymentReturnHandled.current
    ) {
      return
    }
    paymentReturnHandled.current = true
    ;(async () => {
      try {
        const result = await finalizeDomainTransferIn({
          invoiceId: search.invoiceId!,
          organizationId: orgId,
        })
        if (result.status === DomainPurchaseStatus.Succeeded) {
          await Promise.all([
            queryClient.refetchQueries({
              queryKey: ['domains', 'organization', orgId],
            }),
            queryClient.invalidateQueries({
              queryKey: ['domain', result.domainId],
            }),
          ])
          toast.success(t('Transfer payment confirmed'))
          navigate({
            to: '/organizations/$orgId/domains/$domainId',
            params: { orgId, domainId: result.domainId },
            replace: true,
          })
        } else {
          toast.error(t('Transfer could not be completed'))
          navigate({
            to: '/organizations/$orgId/domains/transfer-in',
            params: { orgId },
            search: {},
            replace: true,
          })
        }
      } catch (e) {
        toast.error(
          e instanceof Error ? e.message : t('Failed to complete transfer'),
        )
        navigate({
          to: '/organizations/$orgId/domains/transfer-in',
          params: { orgId },
          search: {},
          replace: true,
        })
      }
    })()
  }, [search.payment, search.invoiceId, orgId, navigate, queryClient, t])

  const completedPaymentMethods = useMemo(
    () => paymentMethods.filter((pm) => pm.last4),
    [paymentMethods],
  )

  const transferMutation = useMutation({
    mutationFn: async () => {
      if (!orgId) throw new Error(t('Organization is required'))
      if (!dnsChoice)
        throw new Error(t('Review DNS hosting before starting the transfer.'))
      if (atLimit) {
        throw new Error(
          `${t('Your current plan includes up to')} ${domainsLimit} ${t('domains')}.`,
        )
      }
      const domain = domainInput.trim().toLowerCase()
      if (!domain || !domain.includes('.')) {
        throw new Error(t('Enter a full domain name (e.g. example.com)'))
      }
      if (!hasTransferQuote) {
        throw new Error(t('A valid transfer price is required to continue.'))
      }
      if (!authCode.trim()) {
        throw new Error(t('Authorization code is required'))
      }
      if (!paymentMethodId) {
        throw new Error(t('Select a payment method'))
      }

      const purchase = await createDomainTransferIn({
        domain,
        organizationId: orgId,
        authCode: authCode.trim(),
        dnsChoice,
        paymentMethodId,
      })

      if (purchase.status === DomainPurchaseStatus.Succeeded) {
        return { kind: 'done' as const, domainId: purchase.domainId }
      }

      if (purchase.clientSecret) {
        await confirmPayment({
          clientSecret: purchase.clientSecret,
        })
      }

      const finalized = await finalizeDomainTransferIn({
        invoiceId: purchase.$id,
        organizationId: orgId,
      })
      if (finalized.status !== DomainPurchaseStatus.Succeeded) {
        throw new Error(t('Transfer could not be completed. Please try again.'))
      }
      return { kind: 'done' as const, domainId: finalized.domainId }
    },
    onSuccess: async (result) => {
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: ['domains', 'organization', orgId],
        }),
        queryClient.invalidateQueries({
          queryKey: ['domain', result.domainId],
        }),
      ])
      toast.success(t('Domain transfer started'))
      navigate({
        to: '/organizations/$orgId/domains/$domainId',
        params: { orgId: orgId!, domainId: result.domainId },
      })
    },
    onError: (e: Error) => {
      toast.error(getErrorMessage(e))
    },
  })

  const canStartTransfer =
    !transferMutation.isPending &&
    !atLimit &&
    !!dnsChoice &&
    !isCheckingOrganization &&
    !existingDomainQuery.isError &&
    hasTransferQuote &&
    completedPaymentMethods.length > 0 &&
    !!paymentMethodId &&
    domainInput.trim().includes('.') &&
    authCode.trim().length > 0

  if (!orgId) return null

  return (
    <WizardLayout
      title={t('Transfer domain in')}
      fallbackPath={fallbackPath}
      fullscreen
      useSidebar
      footerAlign="right"
      sidebar={
        <TransferDomainInSummary
          quotedDomain={canQuoteDomain ? normalizedDomain : ''}
          isPriceLoading={
            canQuoteDomain &&
            (normalizedDomain !== debouncedPriceDomain ||
              isCheckingOrganization ||
              priceQuery.isFetching)
          }
          priceError={
            normalizedDomain === debouncedPriceDomain && priceQuery.isError
          }
          quote={isQuoteCurrent ? priceQuery.data : undefined}
          onRetry={() => void priceQuery.refetch()}
        />
      }
      footer={
        <>
          <Button
            variant="outline"
            type="button"
            disabled={transferMutation.isPending}
            onClick={() =>
              navigate({
                to: '/organizations/$orgId/domains',
                params: { orgId },
              })
            }
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            disabled={!canStartTransfer}
            onClick={() => transferMutation.mutate()}
          >
            {t('Start transfer')}
          </Button>
        </>
      }
    >
      <div className="w-full min-w-0 space-y-6 lg:max-w-none">
        <div>
          <h2 className="text-[15px] font-semibold text-foreground">
            {t('Transfer an existing domain')}
          </h2>
          <p className="mt-1 text-[13px] text-muted-foreground">
            {t(
              'Request a transfer into this organization using the authorization code from your current registrar. Registry fees are shown in the summary as you type the domain name.',
            )}
          </p>
          {atLimit ? (
            <p className="mt-2 text-[12px] text-amber-600 dark:text-amber-400">
              {t('Your current plan includes up to')} {domainsLimit}{' '}
              {t('domains')}.{' '}
              <UpgradePlanLink
                orgId={orgId}
                analytics="transfer-domain-upgrade"
              />{' '}
              {t('to transfer another domain.')}
            </p>
          ) : null}
        </div>

        <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
          <div className="px-6 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Domain')}
            </h3>
            <p className="text-[13px] text-muted-foreground mt-2">
              {t('Full hostname and the auth code your registrar provided.')}
            </p>
          </div>
          <div className="border-t border-border" />
          <div className="px-6 py-4 space-y-4">
            <div className="space-y-1.5">
              <Label htmlFor="td-domain" className="text-[13px]">
                {t('Domain name')}
              </Label>
              <Input
                id="td-domain"
                value={domainInput}
                onChange={(e) => {
                  setApproval(null)
                  setDomainInput(e.target.value)
                }}
                placeholder="example.com"
                className="h-9 text-[13px] font-mono"
                aria-invalid={
                  domainError || isAlreadyInOrganization || isQuoteMissing
                    ? true
                    : undefined
                }
              />
              {domainError ? (
                <p className="text-[12px] text-destructive">{domainError}</p>
              ) : isAlreadyInOrganization ? (
                <p className="text-[12px] text-destructive">
                  {t('Already in this organization')}
                </p>
              ) : isQuoteMissing ? (
                <p className="text-[12px] text-destructive">
                  {t(
                    "This domain can't be transferred. Check the name and try again.",
                  )}
                </p>
              ) : null}
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="td-auth" className="text-[13px]">
                {t('Authorization code')}
              </Label>
              <div className="flex gap-2">
                <Input
                  id="td-auth"
                  type={authCodeRevealed ? 'text' : 'password'}
                  value={authCode}
                  onChange={(e) => setAuthCode(e.target.value)}
                  placeholder={t('From your current registrar')}
                  className="h-9 text-[13px] font-mono"
                  autoComplete="off"
                />
                <Button
                  type="button"
                  variant="outline"
                  size="icon"
                  className="h-9 w-9 shrink-0"
                  onClick={() => setAuthCodeRevealed((v) => !v)}
                  title={authCodeRevealed ? t('Hide code') : t('Show code')}
                  aria-label={
                    authCodeRevealed ? t('Hide code') : t('Show code')
                  }
                >
                  {authCodeRevealed ? (
                    <EyeOff className="h-4 w-4" />
                  ) : (
                    <Eye className="h-4 w-4" />
                  )}
                </Button>
              </div>
            </div>
          </div>
        </div>

        {isDomainValid &&
          normalizedDomain === apexDomain &&
          !isAlreadyInOrganization &&
          !isCheckingOrganization &&
          !existingDomainQuery.isError && (
            <TransferDnsChoice
              key={normalizedDomain}
              domain={normalizedDomain}
              domainId={existing?.$id}
              teamId={orgId}
              onChange={(choice) =>
                setApproval(
                  choice ? { domain: normalizedDomain, choice } : null,
                )
              }
            />
          )}
        {existingDomainQuery.isError && (
          <p role="alert" className="text-sm text-destructive">
            {t(
              'Could not check the existing domain. Refresh before continuing.',
            )}
          </p>
        )}

        <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
          <div className="px-6 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Payment')}
            </h3>
            <p className="text-[13px] text-muted-foreground mt-2">
              {t('Transfer fees are charged to the selected payment method.')}
            </p>
          </div>
          <div className="border-t border-border" />
          <div className="px-6 py-4">
            <PaymentMethodDropdown
              paymentMethods={paymentMethods}
              selectedPaymentMethodId={paymentMethodId}
              onPaymentMethodSelect={setPaymentMethodId}
              onAddPaymentMethod={() => setPaymentModalOpen(true)}
            />
          </div>
        </div>
      </div>

      <PaymentModal
        open={paymentModalOpen}
        onOpenChange={setPaymentModalOpen}
        organizationId={orgId}
        onSuccess={() => setPaymentModalOpen(false)}
        elevatedForWizard
      />
    </WizardLayout>
  )
}

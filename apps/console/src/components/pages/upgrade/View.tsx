import { useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate, useSearch, Link } from '@tanstack/react-router'
import { useQueryClient } from '@tanstack/react-query'
import { ID, type Models } from '@appwrite.io/console'
import { Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ChangePlanWizardFullscreen } from '@/components/pages/organizations/$orgId/billing/ChangePlanWizardFullscreen'
import type { PaymentMethodFormHandle } from '@/components/pages/organizations/$orgId/billing/PaymentMethodForm'
import {
  formatCurrency,
  formatPaymentCardBrand,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { useSelectableBillingPlans } from '@/hooks/use-selectable-billing-plans'
import {
  useUpgradePageAnalytics,
  type UpgradeAttempt,
} from '@/hooks/use-upgrade-page-analytics'
import {
  fetchPaymentMethods,
  useBillingAddresses,
  useCouponAccount,
  useCreateOrganization,
  useEstimationCreateOrganization,
  useOrganizationById,
  useOrganizationPlan,
  useOrganizations,
  usePaymentMethods,
  usePlanEstimation,
  useUpdateOrganizationPlan,
  useUpdateOrganizationTaxId,
  useValidateOrganization,
} from '@/lib/react-query/hooks'
import {
  isOrganizationWriteResult,
  refreshOrganizationBilling,
  seedCreatedOrganization,
} from '@/lib/billing/organization-plan-cache'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'
import { prefetchOrganizationOverviewData } from '@/lib/organization-overview-prefetch'
import {
  measureOpenAiAdsCheckoutStarted,
  measureOpenAiAdsSubscriptionCreated,
} from '@/lib/openai-ads'
import { linkSourcesBeforeUpgrade } from '@/lib/marketing/utm'
import { confirmPayment } from '@/lib/utils/stripe'
import {
  compareBillingPlanRefs,
  getPlanCanonicalFromRecord,
  isFreePlanRef,
  resolveBillingPlanRecord,
  resolveOrganizationPlanDisplayLabel,
} from '@/lib/utils/plan-filter'
import { pricingPlans } from '@/lib/pricing/plans'
import {
  getProPlanBadgeLabelForPlans,
  startPricingPlan,
} from '@/lib/pricing/start-plan'
import type { BillingPlanTier } from '@/lib/constants/billing-plan'
import { AlertTriangle } from '@/lib/icons'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { PlanCards, type PlanCardOption } from './PlanCards'
import { OrderSummary, getCheckoutTotals } from './OrderSummary'
import { PaymentDetails, type PaymentSource } from './PaymentDetails'
import { BillingAddress } from './BillingAddress'
import { Completion, type UpgradeCompletion } from './Completion'

type PlanRecord = {
  $id?: string
  name?: string
  order?: number
  price?: number
  desc?: string
  description?: string
  selfService?: boolean
}

/** Where a submission is, for the button and for analytics on failure. */
type Phase =
  | 'saving-card'
  | 'submitting'
  | 'confirming-payment'
  | 'activating'
  | 'refreshing'

/** A free org, including one moving to Free, takes the account's free slot. */
function usesFreeOrganizationSlot(org: {
  plan?: string
  billingPlanDowngrade?: unknown
}) {
  return org.plan === 'free' || !!org.billingPlanDowngrade
}

function pricingCardFor(canonical: string) {
  if (canonical === 'start') return startPricingPlan
  return pricingPlans.find((plan) => plan.id === canonical)
}

/**
 * The upgrade page as plan cards and a checkout.
 * Paid upgrades and new organizations stay here; a downgrade, and Stripe's
 * return after authentication, go to the plan change wizard, which handles
 * them in full.
 */
export function View() {
  const search = useSearch({ from: '/_public/upgrade' })
  const orgId = search.orgId
  const isCreateMode = !orgId
  const { organization } = useOrganizationById(orgId)
  const { plan: currentPlan } = useOrganizationPlan(orgId)
  const { selectablePlans, isLoading: plansLoading } =
    useSelectableBillingPlans(isCreateMode ? null : organization?.billingPlan)

  const currentPlanId = isCreateMode ? null : (organization?.billingPlan ?? null)
  const catalog = useMemo<Record<string, PlanRecord>>(
    () =>
      currentPlan?.$id && currentPlan.$id === currentPlanId
        ? { ...selectablePlans, [currentPlan.$id]: currentPlan }
        : selectablePlans,
    [selectablePlans, currentPlan, currentPlanId],
  )

  // The visitor's country refetches whenever a new screen reads it, and a
  // failed lookup refetches on every mount. Only the first lookup holds the
  // page: going back to the skeleton would unmount the checkout, whose own
  // mount refetches the country again, in a loop.
  const [plansReady, setPlansReady] = useState(false)
  if (!plansLoading && !plansReady) setPlansReady(true)

  const loading = !plansReady || (!isCreateMode && !organization)
  if (loading) return <LoadingLayout isCreateMode={isCreateMode} />

  const planParam =
    search.plan && search.plan in selectablePlans ? search.plan : null
  const action = planParam
    ? getPlanAction(planParam, currentPlanId, catalog)
    : null

  if (
    search.type === 'payment_confirmed' ||
    (action === 'downgrade' && search.step !== 'plans')
  ) {
    return <ChangePlanWizardFullscreen />
  }

  return (
    <Checkout
      organization={organization ?? undefined}
      currentPlanId={currentPlanId}
      selfService={isCreateMode || currentPlan?.selfService !== false}
      catalog={catalog}
      selectablePlans={selectablePlans}
      checkoutPlanId={
        planParam &&
        search.step !== 'plans' &&
        (action === 'upgrade' || action === 'create')
          ? planParam
          : null
      }
    />
  )
}

function getPlanAction(
  planId: string,
  currentPlanId: string | null,
  catalog: Record<string, PlanRecord>,
): PlanCardOption['action'] {
  if (!currentPlanId) return 'create'
  if (
    isFreePlanRef(planId, catalog) &&
    !isFreePlanRef(currentPlanId, catalog)
  ) {
    return 'downgrade'
  }
  const comparison = compareBillingPlanRefs(currentPlanId, planId, catalog)
  if (comparison === 'same') return 'current'
  if (comparison === 'downgrade') return 'downgrade'
  if (comparison === 'upgrade') return 'upgrade'
  const currentPrice = resolveBillingPlanRecord(currentPlanId, catalog)?.price
  const price = resolveBillingPlanRecord(planId, catalog)?.price
  return (price ?? 0) < (currentPrice ?? 0) ? 'downgrade' : 'upgrade'
}

function Checkout({
  organization,
  currentPlanId,
  selfService,
  catalog,
  selectablePlans,
  checkoutPlanId: requestedPlanId,
}: {
  organization: Models.Organization | undefined
  currentPlanId: string | null
  selfService: boolean
  catalog: Record<string, PlanRecord>
  selectablePlans: Record<string, PlanRecord>
  /** The plan being paid for; null shows the plan cards. */
  checkoutPlanId: string | null
}) {
  const t = useT()
  const navigate = useNavigate()
  const search = useSearch({ from: '/_public/upgrade' })
  const queryClient = useQueryClient()
  const { account } = useAuth()
  const accountId = (account as Models.User | undefined)?.$id
  const orgId = organization?.$id
  const isCreateMode = !orgId
  const { organizations } = useOrganizations()

  const updatePlan = useUpdateOrganizationPlan()
  const createOrganization = useCreateOrganization()
  const validateOrganization = useValidateOrganization()
  const updateTaxId = useUpdateOrganizationTaxId()

  const [phase, setPhase] = useState<Phase | null>(null)
  const submitting = phase !== null
  const [completion, setCompletion] = useState<UpgradeCompletion | null>(null)

  // Held from submit to the completion screen: the plan change refetches the
  // organization, its new plan reads as current, and the page would fall back
  // to the plan cards until the completion screen replaced it.
  const checkoutPlanIdRef = useRef(requestedPlanId)
  if (!submitting && !completion) checkoutPlanIdRef.current = requestedPlanId
  const checkoutPlanId = checkoutPlanIdRef.current

  const hasFreeOrgs = organizations.some(
    (org) => usesFreeOrganizationSlot(org) && org.$id !== orgId,
  )

  // ---------- plans ----------

  const planOptions = useMemo<PlanCardOption[]>(() => {
    const entries = Object.entries(catalog)
      .filter(([, plan]) => !!plan)
      .sort(([, a], [, b]) => (a.order ?? 999) - (b.order ?? 999))
    return entries.map(([id, plan]) => {
      const canonical = getPlanCanonicalFromRecord(id, catalog)
      const action = getPlanAction(id, currentPlanId, catalog)
      const freeTaken =
        isCreateMode && canonical === 'free' && hasFreeOrgs
      return {
        id,
        name: resolveOrganizationPlanDisplayLabel({
          billingPlan: id,
          planName: plan.name ?? null,
          planId: plan.$id,
        }),
        price: plan.price ?? 0,
        card: pricingCardFor(canonical),
        description: plan.desc ?? plan.description,
        action,
        disabledReason: freeTaken
          ? t('Only one free organization per account.')
          : action !== 'current' && !(id in selectablePlans)
            ? t('No longer available.')
            : undefined,
      }
    })
  }, [catalog, currentPlanId, isCreateMode, hasFreeOrgs, selectablePlans, t])

  const recommended = planOptions.find(
    (plan) => getPlanCanonicalFromRecord(plan.id, catalog) === 'pro',
  )
  const recommendedLabel = getProPlanBadgeLabelForPlans(
    Object.entries(catalog),
  )

  const selectedPlan = checkoutPlanId
    ? planOptions.find((plan) => plan.id === checkoutPlanId)
    : undefined
  const planPrice = selectedPlan?.price ?? 0
  const isPaidPlan = planPrice > 0

  const getAttempt = (planId: string): UpgradeAttempt => {
    const toPlan = getPlanCanonicalFromRecord(planId, catalog)
    const action = getPlanAction(planId, currentPlanId, catalog)
    return {
      toPlan,
      direction: action === 'current' ? 'same' : action,
    }
  }

  // ---------- payment ----------

  const { paymentMethods, isLoading: paymentMethodsLoading } =
    usePaymentMethods()
  const liveSavedMethods = useMemo(
    () => paymentMethods.filter((method) => !!method.last4),
    [paymentMethods],
  )
  // Held while submitting: the plan change refetches the cards, and a new
  // card showing up must not swap the column (and unmount the card form).
  const savedMethodsRef = useRef(liveSavedMethods)
  if (!submitting) savedMethodsRef.current = liveSavedMethods
  const savedMethods = savedMethodsRef.current
  const hasSaved = savedMethods.length > 0
  const [pickedSource, setPickedSource] = useState<PaymentSource | null>(null)
  const source: PaymentSource = pickedSource ?? (hasSaved ? 'saved' : 'new')
  const [pickedMethodId, setPickedMethodId] = useState<string | null>(null)
  const selectedMethodId =
    pickedMethodId ??
    savedMethods.find(
      (method) =>
        method.$id === organization?.paymentMethodId && !method.expired,
    )?.$id ??
    savedMethods.find((method) => !method.expired)?.$id
  const cardFormRef = useRef<PaymentMethodFormHandle | null>(null)

  const { addresses: billingAddresses, isLoading: addressesLoading } =
    useBillingAddresses()
  const [pickedAddressId, setPickedAddressId] = useState<string | null>(null)
  const selectedAddress =
    billingAddresses.find((address) => address.$id === pickedAddressId) ??
    billingAddresses.find(
      (address) => address.$id === organization?.billingAddressId,
    ) ??
    billingAddresses[0]
  const gstin = selectedAddress?.country === 'IN'

  const [organizationName, setOrganizationName] = useState('')
  // A tax ID already on the organization opens the business section filled.
  const [business, setBusiness] = useState(() => !!organization?.billingTaxId)
  const [taxId, setTaxId] = useState(() => organization?.billingTaxId ?? '')
  // GSTINs are upper case, and a saved one may not be.
  const taxIdValue = gstin ? taxId.toUpperCase() : taxId
  const businessTaxId = business ? taxIdValue.trim() : ''
  const [budget, setBudget] = useState<number | undefined>(undefined)
  /** A card this visit saved, charged again on a retry. */
  const savedCardIdRef = useRef<string | null>(null)

  // ---------- coupon ----------

  const couponCodeFromUrl = search.code?.trim() || null
  const { coupon: couponFromUrl } = useCouponAccount(couponCodeFromUrl)
  const [coupon, setCoupon] = useState<Models.Coupon | null>(null)
  useEffect(() => {
    if (couponFromUrl) setCoupon(couponFromUrl)
  }, [couponFromUrl])
  const couponId = coupon
    ? (coupon.code ?? coupon.$id)?.trim() || undefined
    : undefined

  // ---------- estimate ----------

  const estimatePlan =
    checkoutPlanId && isPaidPlan
      ? (checkoutPlanId as BillingPlanTier)
      : null
  const updateEstimation = usePlanEstimation(
    isCreateMode ? null : orgId,
    isCreateMode ? null : estimatePlan,
    couponId,
  )
  const createEstimationMethodId =
    isCreateMode && source === 'saved' ? selectedMethodId : null
  const createEstimation = useEstimationCreateOrganization(
    isCreateMode ? estimatePlan : null,
    couponId,
    undefined,
    createEstimationMethodId,
  )
  const estimation = isCreateMode ? createEstimation : updateEstimation
  const awaitingCard = isCreateMode && !createEstimationMethodId
  const totals = getCheckoutTotals(estimation.estimation, planPrice)

  // ---------- why the button is off ----------

  const submitBlock = useMemo<{ code: string; message: string } | null>(() => {
    if (!selectedPlan) return { code: 'no_plan', message: '' }
    if (isCreateMode && !organizationName.trim()) {
      return {
        code: 'no_name',
        message: t('Enter an organization name.'),
      }
    }
    if (isPaidPlan && source === 'saved' && !selectedMethodId) {
      return {
        code: 'no_payment_method',
        message: t('Pick a card, or add a new one.'),
      }
    }
    if (isPaidPlan && !selectedAddress) {
      return {
        code: 'no_billing_address',
        message: addressesLoading ? '' : t('Add a billing address.'),
      }
    }
    if (isPaidPlan && gstin && !selectedAddress?.state) {
      return {
        code: 'billing_address_state',
        message: t('Add a state to your billing address.'),
      }
    }
    if (isPaidPlan && gstin && business && !GSTIN_PATTERN.test(businessTaxId)) {
      return { code: 'invalid_gstin', message: t('Enter a valid GSTIN.') }
    }
    return null
  }, [
    selectedPlan,
    isCreateMode,
    organizationName,
    isPaidPlan,
    source,
    selectedMethodId,
    selectedAddress,
    addressesLoading,
    gstin,
    business,
    businessTaxId,
    t,
  ])

  const upgradeAnalytics = useUpgradePageAnalytics({
    ready: !paymentMethodsLoading && !addressesLoading,
    paymentReturn: false,
    mode: isCreateMode ? 'create' : 'change',
    fromPlan: isCreateMode
      ? 'none'
      : getPlanCanonicalFromRecord(currentPlanId, catalog),
    accountId,
    preselectedPlan: search.plan
      ? getPlanCanonicalFromRecord(search.plan, catalog)
      : undefined,
    hasCard: hasSaved,
    hasCoupon: !!couponCodeFromUrl,
    blocker: checkoutPlanId ? (submitBlock?.code ?? 'none') : 'no_plan',
  })

  useEffect(() => {
    if (estimation.error) upgradeAnalytics.estimateFailed(estimation.error)
  }, [estimation.error, upgradeAnalytics])

  // ---------- navigation ----------

  const showPlans = () =>
    navigate({
      to: '/upgrade',
      search: { ...search, plan: undefined, step: undefined },
    })

  const choosePlan = (planId: string) => {
    upgradeAnalytics.planSelected(getAttempt(planId))
    navigate({
      to: '/upgrade',
      search: {
        ...search,
        plan: planId,
        step: getPlanAction(planId, currentPlanId, catalog) === 'downgrade'
          ? undefined
          : 'checkout',
      },
    })
  }

  // ---------- submit ----------

  const measureCheckoutStarted = () => {
    if (!accountId || !checkoutPlanId || !isPaidPlan) return
    measureOpenAiAdsCheckoutStarted(accountId, {
      id: checkoutPlanId,
      price: planPrice,
    })
  }

  /** The card to charge: the picked saved one, or the new one, saved now. */
  const resolvePaymentMethod = async (): Promise<Models.PaymentMethod | null> => {
    if (source === 'saved') {
      return savedMethods.find((method) => method.$id === selectedMethodId) ?? null
    }
    setPhase('saving-card')
    const id = (await cardFormRef.current?.submit()) ?? null
    if (!id) return null
    savedCardIdRef.current = id
    upgradeAnalytics.paymentAdded()
    measureCheckoutStarted()
    // Read past the cache: its refetch would re-render the column mid-submit.
    const { paymentMethods: fresh } = await fetchPaymentMethods()
    return fresh.find((method) => method.$id === id) ?? null
  }

  const handleSubmit = async () => {
    if (!checkoutPlanId || submitBlock || submitting) return
    const attempt = getAttempt(checkoutPlanId)
    let step: Phase = 'saving-card'
    let authenticated = false
    let createdOrgId: string | null = null

    try {
      const method = isPaidPlan ? await resolvePaymentMethod() : null
      if (isPaidPlan && !method) {
        setPhase(null)
        return
      }

      measureCheckoutStarted()
      upgradeAnalytics.submitted(attempt, {
        coupon: !!coupon,
        budget: budget !== undefined,
        taxId: !!businessTaxId,
      })
      step = 'submitting'
      setPhase(step)
      if (isPaidPlan) await linkSourcesBeforeUpgrade()

      let result: unknown
      let targetOrgId: string
      if (isCreateMode) {
        targetOrgId = ID.unique()
        result = await createOrganization.mutateAsync({
          organizationId: targetOrgId,
          name: organizationName.trim(),
          billingPlan: checkoutPlanId as BillingPlanTier,
          paymentMethodId: method?.$id,
          billingAddressId: isPaidPlan ? selectedAddress?.$id : undefined,
          couponId: isPaidPlan ? couponId : undefined,
          budget,
          taxId: businessTaxId || null,
        })
        const created = result as { $id?: string }
        targetOrgId = created?.$id || targetOrgId
        createdOrgId = targetOrgId
        seedCreatedOrganization(
          queryClient,
          isOrganizationWriteResult(result)
            ? (result as unknown as { $id: string })
            : { $id: targetOrgId, name: organizationName.trim() },
        )
      } else {
        targetOrgId = orgId!
        result = await updatePlan.mutateAsync({
          organizationId: targetOrgId,
          billingPlan: checkoutPlanId as BillingPlanTier,
          paymentMethodId: method!.$id,
          billingAddressId: selectedAddress?.$id,
          couponId,
          invites: [],
          budget,
          taxId: businessTaxId || null,
        })
      }

      const payment = result as { clientSecret?: string; status?: unknown }
      const needsAction =
        payment?.status === 'requires_action' ||
        payment?.status === 'requires_authentication'
      if (needsAction && !payment?.clientSecret) {
        throw new Error(
          t(
            'Payment authentication is required but the server did not return a client secret.',
          ),
        )
      }
      if (payment?.clientSecret && method) {
        step = 'confirming-payment'
        setPhase(step)
        authenticated = true
        upgradeAnalytics.authentication(attempt)
        await confirmPayment({
          clientSecret: payment.clientSecret,
          paymentMethod: method.providerMethodId || undefined,
        })
      }

      let seed = isOrganizationWriteResult(result) ? result : undefined
      if (isPaidPlan) {
        step = 'activating'
        setPhase(step)
        const validated = await validateOrganization.mutateAsync({
          organizationId: targetOrgId,
          invites: [],
        })
        if (isOrganizationWriteResult(validated)) seed = validated
      }

      // The plan is live; anything after this only stales the UI.
      step = 'refreshing'
      setPhase(step)
      upgradeAnalytics.completed(attempt, { authenticated })
      if (!isCreateMode && organization?.billingTaxId && !businessTaxId) {
        // The plan update keeps a saved tax ID on null. The plan is paid for,
        // so a failed clear only warns and points to the billing settings.
        const cleared = await updateTaxId
          .mutateAsync({ organizationId: targetOrgId, billingTaxId: '' })
          .catch(() => {
            toast.warning(t("Your tax ID couldn't be removed"), {
              description: t('Remove it from the billing settings.'),
              action: {
                label: t('Billing settings'),
                onClick: () =>
                  void navigate({
                    to: '/organizations/$orgId/settings/billing',
                    params: { orgId: targetOrgId },
                  }),
              },
            })
            return undefined
          })
        if (isOrganizationWriteResult(cleared)) seed = cleared
      }
      await refreshOrganizationBilling(
        queryClient,
        targetOrgId,
        seed,
        checkoutPlanId,
      )
      if (!isPaidPlan) {
        // A free organization: nothing to confirm, so open it.
        await prefetchOrganizationOverviewData(queryClient, targetOrgId)
        toast.success(t('Organization created successfully'))
        await navigate({
          to: '/organizations/$orgId',
          params: { orgId: targetOrgId },
          replace: true,
        })
        return
      }

      measureOpenAiAdsSubscriptionCreated(targetOrgId)
      void prefetchOrganizationOverviewData(queryClient, targetOrgId).catch(
        () => undefined,
      )
      setCompletion({
        organizationId: targetOrgId,
        organizationName: isCreateMode
          ? organizationName.trim()
          : (organization?.name ?? ''),
        planName: selectedPlan?.name ?? '',
        features: selectedPlan?.card?.features.slice(0, 5) ?? [],
        card: method
          ? `${formatPaymentCardBrand(method.brand)} •••• ${method.last4}`
          : undefined,
        created: isCreateMode,
      })
      setPhase(null)
    } catch (error) {
      if (step !== 'refreshing') upgradeAnalytics.failed(attempt, step, error)
      toast.error(
        error instanceof Error ? error.message : t('Failed to update plan'),
      )
      // A card saved on the way is on file now: a retry charges it.
      if (savedCardIdRef.current) {
        setPickedSource('saved')
        setPickedMethodId(savedCardIdRef.current)
        void queryClient.refetchQueries({ queryKey: ['payment-methods', 'account'] })
      }
      // A created organization exists even if paying for it failed: open it.
      if (createdOrgId) {
        try {
          await prefetchOrganizationOverviewData(queryClient, createdOrgId)
          await navigate({
            to: '/organizations/$orgId',
            params: { orgId: createdOrgId },
            replace: true,
          })
          return
        } catch {
          // Fall back to the checkout.
        }
      }
      setPhase(null)
    }
  }

  // ---------- render ----------

  const fallbackPath = orgId ? `/organizations/${orgId}/settings/billing` : undefined
  const currentPlanName = currentPlanId
    ? resolveOrganizationPlanDisplayLabel({
        billingPlan: currentPlanId,
        planName: catalog[currentPlanId]?.name ?? null,
        planId: catalog[currentPlanId]?.$id,
      })
    : undefined

  if (completion) return <Completion completion={completion} />

  if (!checkoutPlanId || !selectedPlan) {
    return (
      <WizardLayout
        title={isCreateMode ? t('Create organization') : t('Change plan')}
        fullscreen
        useSidebar={false}
        skipInitialFieldFocus
        maxWidth="max-w-[1320px]"
        fallbackPath={fallbackPath}
        closeAnalytics="upgrade-cancel"
      >
        <div className="py-6 sm:py-8">
          {!selfService ? (
            <ManagedPlanNotice orgId={orgId} />
          ) : (
            <PlanCards
              plans={planOptions}
              recommendedId={recommended?.id ?? null}
              recommendedLabel={recommendedLabel}
              orgId={orgId}
              onSelect={choosePlan}
            />
          )}
        </div>
      </WizardLayout>
    )
  }

  const due = totals.dueToday ?? planPrice
  const dueLabel = formatCurrency(due, totals.currency)
  // Credits can cover the first charge; "Pay $0.00" reads like a mistake.
  const charges = isPaidPlan && due > 0
  const submitLabel = isCreateMode
    ? charges
      ? t('Create organization · Pay {amount}').replace('{amount}', dueLabel)
      : t('Create organization')
    : charges
      ? t('Upgrade to {plan} · Pay {amount}')
          .replace('{plan}', selectedPlan.name)
          .replace('{amount}', dueLabel)
      : t('Upgrade to {plan}').replace('{plan}', selectedPlan.name)
  const phaseLabel: Record<Phase, string> = {
    'saving-card': t('Saving card...'),
    submitting: isCreateMode
      ? t('Creating organization...')
      : t('Upgrading...'),
    'confirming-payment': t('Confirming payment...'),
    activating: t('Activating {plan}...').replace('{plan}', selectedPlan.name),
    refreshing: t('Finishing up...'),
  }

  const submitButton = (
    <div className="space-y-2.5">
      <Button
        className="h-10 w-full text-[14px]"
        onClick={() => void handleSubmit()}
        disabled={!!submitBlock || submitting}
        {...analyticsAttrs(isCreateMode ? 'upgrade-create-org' : 'upgrade-submit')}
      >
        {submitting ? (
          <>
            <Loader2 className="size-4 animate-spin" />
            {phaseLabel[phase]}
          </>
        ) : (
          submitLabel
        )}
      </Button>
      {submitBlock?.message && !submitting ? (
        <p className="text-center text-[12px] text-muted-foreground" role="status">
          {submitBlock.message}
        </p>
      ) : null}
    </div>
  )

  const summary = (
    <OrderSummary
      organizationName={organization?.name}
      currentPlanName={currentPlanName}
      isCreateMode={isCreateMode}
      nameValue={organizationName}
      onNameChange={setOrganizationName}
      planName={selectedPlan.name}
      planPrice={planPrice}
      estimation={estimation.estimation}
      estimationLoading={estimation.isLoading || estimation.isFetching}
      estimationError={estimation.error}
      onRetryEstimation={() => void estimation.refetch()}
      awaitingCard={awaitingCard}
      coupon={coupon}
      onCouponApply={(applied) => {
        setCoupon(applied)
        upgradeAnalytics.couponApplied()
      }}
      onCouponRemove={() => setCoupon(null)}
      business={business}
      onBusinessChange={setBusiness}
      taxId={taxIdValue}
      onTaxIdChange={setTaxId}
      gstin={gstin}
      budget={budget}
      onBudgetChange={setBudget}
      onChangePlan={showPlans}
      disabled={submitting}
    />
  )

  return (
    <WizardLayout
      title={
        isCreateMode
          ? t('Create organization')
          : t('Upgrade to {plan}').replace('{plan}', selectedPlan.name)
      }
      fullscreen
      useSidebar={false}
      skipInitialFieldFocus={!isCreateMode}
      showBackButton
      backButtonLabel="Back to plans"
      onBack={showPlans}
      maxWidth="max-w-[1080px]"
      fallbackPath={fallbackPath}
      closeAnalytics="upgrade-cancel"
    >
      <div className="py-6 sm:py-10">
        {isPaidPlan ? (
          <div className="grid overflow-hidden rounded-xl border border-border bg-card/50 lg:grid-cols-2">
            <div className="p-6 sm:p-8">{summary}</div>
            <div className="flex flex-col gap-6 border-t border-border bg-card p-6 sm:p-8 lg:border-s lg:border-t-0">
              {paymentMethodsLoading ? (
                // Loaded with the page; until then, the column's own height.
                <div className="min-h-[276px]" aria-busy />
              ) : (
                <PaymentDetails
                  savedMethods={savedMethods}
                  defaultMethodId={organization?.paymentMethodId}
                  source={source}
                  onSourceChange={setPickedSource}
                  selectedMethodId={selectedMethodId}
                  onSelectMethod={setPickedMethodId}
                  organizationId={orgId}
                  formRef={cardFormRef}
                  onCardError={(error) => {
                    // The card form loads behind the saved cards too; count
                    // its failures only when it is the one being used.
                    if (source === 'new') upgradeAnalytics.paymentFailed(error)
                  }}
                  disabled={submitting}
                />
              )}
              <BillingAddress
                addresses={billingAddresses}
                selectedId={selectedAddress?.$id}
                onSelect={setPickedAddressId}
                disabled={submitting}
              />
              <div className="mt-auto border-t border-border pt-6">
                {submitButton}
              </div>
            </div>
          </div>
        ) : (
          <div className="mx-auto max-w-md space-y-6 rounded-xl border border-border bg-card/50 p-6 sm:p-8">
            {summary}
            {submitButton}
          </div>
        )}
      </div>
    </WizardLayout>
  )
}

function ManagedPlanNotice({ orgId }: { orgId?: string }) {
  const t = useT()
  return (
    <Alert className="mx-auto max-w-xl">
      <AlertTriangle className="h-4 w-4" />
      <AlertTitle>{t('Custom plan')}</AlertTitle>
      <AlertDescription className="mt-2">
        {t(
          'You are on a custom plan. To change your plan, contact your customer success manager or',
        )}{' '}
        {orgId ? (
          <Link
            to="/organizations/$orgId/support"
            params={{ orgId }}
            className="underline hover:text-foreground"
          >
            {t('contact support')}
          </Link>
        ) : (
          t('contact support')
        )}
        .
      </AlertDescription>
    </Alert>
  )
}

/** The page's frame while plans load: the header alone, no placeholders. */
function LoadingLayout({ isCreateMode }: { isCreateMode: boolean }) {
  const t = useT()
  return (
    <WizardLayout
      title={isCreateMode ? t('Create organization') : t('Change plan')}
      fullscreen
      useSidebar={false}
      skipInitialFieldFocus
      maxWidth="max-w-[1320px]"
    >
      {null}
    </WizardLayout>
  )
}

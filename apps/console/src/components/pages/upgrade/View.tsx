import { useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate, useSearch, Link } from '@tanstack/react-router'
import { useQuery, useQueryClient } from '@tanstack/react-query'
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
  organizationBillingAddressQueryOptions,
  useBillingCurrency,
  useCouponAccount,
  useCreateOrganization,
  useEstimationCreateOrganization,
  useOrganizationById,
  useOrganizationPlan,
  useOrganizations,
  usePaymentMethods,
  usePlanEstimation,
  useUpdateOrganizationPlan,
  useValidateOrganization,
} from '@/lib/react-query/hooks'
import {
  isOrganizationWriteResult,
  refreshOrganizationBilling,
  seedCreatedOrganization,
} from '@/lib/billing/organization-plan-cache'
import {
  DEFAULT_BILLING_INTERVAL,
  getAnnualSavings,
  getIntervalCounterpart,
  getPlanInterval,
  isAnnualPlanId,
  isIntervalSwitch,
  type BillingInterval,
} from '@/lib/billing/annual-plans'
import { getPlanPriceIn } from '@/lib/billing/currency'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'
import { isPaymentAuthentication } from '@/lib/billing/addons'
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
  isMovingToFreePlan,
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
import {
  OrderSummary,
  getAnnualRenewal,
  getCheckoutTotals,
} from './OrderSummary'
import { PaymentDetails, type PaymentSource } from './PaymentDetails'
import { Completion, type UpgradeCompletion } from './Completion'

type PlanRecord = {
  $id?: string
  name?: string
  order?: number
  price?: number
  currency?: string
  prices?: Record<string, number>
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
  return org.plan === 'free' || isMovingToFreePlan(org)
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
  const catalog = useMemo<Record<string, PlanRecord>>(() => {
    const plans: Record<string, PlanRecord> =
      currentPlan?.$id && currentPlan.$id === currentPlanId
        ? { ...selectablePlans, [currentPlan.$id]: currentPlan }
        : selectablePlans
    // Cloud starts an annual term only from an equal or a lower plan: anything
    // above it moves to the monthly plan first, so it is offered just that.
    return Object.fromEntries(
      Object.entries(plans).filter(
        ([id]) =>
          !isAnnualPlanId(id) ||
          getPlanAction(id, currentPlanId, plans) !== 'downgrade',
      ),
    )
  }, [selectablePlans, currentPlan, currentPlanId])

  // The visitor's country refetches whenever a new screen reads it, and a
  // failed lookup refetches on every mount. Only the first lookup holds the
  // page: going back to the skeleton would unmount the checkout, whose own
  // mount refetches the country again, in a loop.
  const [plansReady, setPlansReady] = useState(false)
  // An organization whose currency may change waits for Cloud's answer too, so
  // the prices do not switch under the reader.
  const { isLoading: currencyLoading } = useBillingCurrency(organization)
  if (
    !plansLoading &&
    !currencyLoading &&
    (isCreateMode || organization) &&
    !plansReady
  ) {
    setPlansReady(true)
  }

  const loading = !plansReady || (!isCreateMode && !organization)
  if (loading) return <LoadingLayout isCreateMode={isCreateMode} />

  const planParam =
    search.plan && search.plan in selectablePlans && search.plan in catalog
      ? search.plan
      : null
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
  const accountId = account?.$id
  const orgId = organization?.$id
  const isCreateMode = !orgId
  const { organizations } = useOrganizations()

  const updatePlan = useUpdateOrganizationPlan()
  const createOrganization = useCreateOrganization()
  const validateOrganization = useValidateOrganization()

  const [phase, setPhase] = useState<Phase | null>(null)
  const submitting = phase !== null
  const [completion, setCompletion] = useState<UpgradeCompletion | null>(null)

  // Held from submit to the completion screen: the plan change refetches the
  // organization, its new plan reads as current, and the page would fall back
  // to the plan cards until the completion screen replaced it.
  const checkoutPlanIdRef = useRef(requestedPlanId)
  if (!submitting && !completion) checkoutPlanIdRef.current = requestedPlanId
  const checkoutPlanId = checkoutPlanIdRef.current

  // A plan already named in the URL says how it is paid.
  const [interval, setInterval] = useState<BillingInterval>(() =>
    requestedPlanId
      ? getPlanInterval(requestedPlanId)
      : DEFAULT_BILLING_INTERVAL,
  )

  const hasFreeOrgs = organizations.some(
    (org) => usesFreeOrganizationSlot(org) && org.$id !== orgId,
  )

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
  const { currency: billingCurrency, couponInUsd } = useBillingCurrency(
    organization,
    { coupon: !!coupon },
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
      const { price, currency } = getPlanPriceIn(plan, billingCurrency)
      return {
        id,
        name: resolveOrganizationPlanDisplayLabel({
          billingPlan: id,
          planName: plan.name ?? null,
          planId: plan.$id,
        }),
        price,
        currency,
        card: pricingCardFor(canonical),
        description: plan.desc ?? plan.description,
        action,
        intervalSwitch: isIntervalSwitch(currentPlanId, id),
        disabledReason: freeTaken
          ? t('Only one free organization per account.')
          : action !== 'current' && !(id in selectablePlans)
            ? t('No longer available.')
            : undefined,
      }
    })
  }, [
    catalog,
    currentPlanId,
    isCreateMode,
    hasFreeOrgs,
    selectablePlans,
    billingCurrency,
    t,
  ])

  const recommendedLabel = getProPlanBadgeLabelForPlans(
    Object.entries(catalog),
  )

  const selectedPlan = checkoutPlanId
    ? planOptions.find((plan) => plan.id === checkoutPlanId)
    : undefined
  const planPrice = selectedPlan?.price ?? 0
  const planCurrency = selectedPlan?.currency ?? 'USD'
  const isPaidPlan = planPrice > 0
  const planInterval = getPlanInterval(checkoutPlanId)
  // The same plan paid the other way, when this checkout can sell that too.
  const counterpart = checkoutPlanId
    ? planOptions.find(
        (plan) => plan.id === getIntervalCounterpart(checkoutPlanId),
      )
    : undefined
  const counterpartId =
    counterpart &&
    !counterpart.disabledReason &&
    (counterpart.action === 'upgrade' || counterpart.action === 'create')
      ? counterpart.id
      : null

  const getAttempt = (planId: string): UpgradeAttempt => {
    const toPlan = getPlanCanonicalFromRecord(planId, catalog)
    const action = getPlanAction(planId, currentPlanId, catalog)
    return {
      toPlan,
      interval: toPlan === 'free' ? undefined : getPlanInterval(planId),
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

  const { data: billingAddress } = useQuery(
    organizationBillingAddressQueryOptions(
      orgId,
      organization?.billingAddressId,
    ),
  )
  // A new card becomes the organization's primary, so its address wins.
  const [cardCountry, setCardCountry] = useState('')
  const gstin =
    ((source === 'new' && cardCountry) || billingAddress?.country) === 'IN'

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

  // ---------- estimate ----------

  const estimatePlan =
    checkoutPlanId && isPaidPlan
      ? (checkoutPlanId as BillingPlanTier)
      : null
  const updateEstimation = usePlanEstimation(
    isCreateMode ? null : orgId,
    isCreateMode ? null : estimatePlan,
    couponId,
    undefined,
    planCurrency,
  )
  const createEstimationMethodId =
    isCreateMode && source === 'saved' ? selectedMethodId : null
  const createEstimation = useEstimationCreateOrganization(
    isCreateMode ? estimatePlan : null,
    couponId,
    undefined,
    createEstimationMethodId,
    planCurrency,
  )
  const estimation = isCreateMode ? createEstimation : updateEstimation
  const awaitingCard = isCreateMode && !createEstimationMethodId
  const totals = getCheckoutTotals(
    estimation.estimation,
    planPrice,
    planCurrency,
    planInterval,
  )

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
    // BusinessPurchase shows the error under the field.
    if (isPaidPlan && business && gstin && !GSTIN_PATTERN.test(businessTaxId)) {
      return { code: 'invalid_gstin', message: '' }
    }
    return null
  }, [
    selectedPlan,
    isCreateMode,
    organizationName,
    isPaidPlan,
    source,
    selectedMethodId,
    business,
    gstin,
    businessTaxId,
    t,
  ])

  const upgradeAnalytics = useUpgradePageAnalytics({
    ready: !paymentMethodsLoading,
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

  /** The other price of the plan being paid for, in place. */
  const changeCheckoutInterval = (next: BillingInterval) => {
    if (!counterpartId || next === planInterval) return
    setInterval(next)
    navigate({
      to: '/upgrade',
      search: { ...search, plan: counterpartId, step: 'checkout' },
      replace: true,
    })
  }

  // ---------- submit ----------

  const measureCheckoutStarted = () => {
    if (!accountId || !checkoutPlanId || !isPaidPlan) return
    measureOpenAiAdsCheckoutStarted(accountId, {
      id: checkoutPlanId,
      // Ad conversions are reported in USD only.
      price: planCurrency === 'USD' ? planPrice : undefined,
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

      let result:
        | Models.Organization
        | Models.Team
        | Models.PaymentAuthentication
      let targetOrgId: string
      if (isCreateMode) {
        targetOrgId = ID.unique()
        result = await createOrganization.mutateAsync({
          organizationId: targetOrgId,
          name: organizationName.trim(),
          billingPlan: checkoutPlanId as BillingPlanTier,
          paymentMethodId: method?.$id,
          couponId: isPaidPlan ? couponId : undefined,
          budget,
          taxId: businessTaxId || null,
          currency: planCurrency,
        })
        targetOrgId =
          ('$id' in result ? result.$id : result.organizationId) || targetOrgId
        createdOrgId = targetOrgId
        seedCreatedOrganization(
          queryClient,
          '$id' in result
            ? result
            : { $id: targetOrgId, name: organizationName.trim() },
        )
      } else {
        targetOrgId = orgId
        result = await updatePlan.mutateAsync({
          organizationId: targetOrgId,
          billingPlan: checkoutPlanId as BillingPlanTier,
          paymentMethodId: method!.$id,
          couponId,
          invites: [],
          budget,
          taxId: businessTaxId || null,
          currency: planCurrency,
        })
      }

      const payment = isPaymentAuthentication(result) ? result : undefined
      const needsAction =
        'status' in result &&
        (result.status === 'requires_action' ||
          result.status === 'requires_authentication')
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

      measureOpenAiAdsSubscriptionCreated(targetOrgId, {
        id: checkoutPlanId,
        // Ad conversions are reported in USD only.
        price: planCurrency === 'USD' ? planPrice : undefined,
      })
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
        annual: planInterval === 'annual',
        renewsAt: getAnnualRenewal(estimation.estimation),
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
              interval={interval}
              onIntervalChange={setInterval}
              recommendedCard="pro"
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
  const changeLabel = selectedPlan.intervalSwitch
    ? t('Switch to annual')
    : t('Upgrade to {plan}').replace('{plan}', selectedPlan.name)
  const submitLabel = isCreateMode
    ? charges
      ? t('Create organization · Pay {amount}').replace('{amount}', dueLabel)
      : t('Create organization')
    : !charges
      ? changeLabel
      : selectedPlan.intervalSwitch
        ? t('Switch to annual · Pay {amount}').replace('{amount}', dueLabel)
        : t('Upgrade to {plan} · Pay {amount}')
            .replace('{plan}', selectedPlan.name)
            .replace('{amount}', dueLabel)
  const phaseLabel: Record<Phase, string> = {
    'saving-card': t('Saving card...'),
    submitting: isCreateMode
      ? t('Creating organization...')
      : selectedPlan.intervalSwitch
        ? t('Switching to annual...')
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
      cataloguePlanName={catalog[checkoutPlanId]?.name ?? selectedPlan.name}
      planPrice={planPrice}
      planCurrency={planCurrency}
      interval={planInterval}
      onIntervalChange={counterpartId ? changeCheckoutInterval : undefined}
      annualSavings={getAnnualSavings(planOptions)}
      estimation={estimation.estimation}
      estimationLoading={estimation.isLoading || estimation.isFetching}
      estimationError={estimation.error}
      onRetryEstimation={() => void estimation.refetch()}
      awaitingCard={awaitingCard}
      coupon={coupon}
      couponInUsd={couponInUsd}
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
          : changeLabel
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
                  onAddressCountryChange={setCardCountry}
                  onCardError={(error) => {
                    // The card form loads behind the saved cards too; count
                    // its failures only when it is the one being used.
                    if (source === 'new') upgradeAnalytics.paymentFailed(error)
                  }}
                  disabled={submitting}
                />
              )}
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

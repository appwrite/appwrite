import { useMemo, useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { PlanEffective, Query } from '@appwrite.io/console'
import { toast } from 'sonner'
import { DateTimePicker } from '@/components/global/shared/DateTimePicker'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { sdk } from '@/lib/appwrite/sdk'
import { isOneOf, KNOWN_PLANS, PLAN_EFFECTIVE } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import {
  adminInvoiceQueryOptions,
  adminOrganizationQueryOptions,
  useAdminRefresh,
} from '@/lib/react-query/hooks/admin'
import { billingPlansQueryOptions } from '@/lib/react-query/hooks/organizations'
import { formatAmount, PlanBadge } from '../_components/Cells'
import {
  ActionDialog,
  Field,
  OptionSelect,
  Subject,
  toastActionError,
} from './ActionDialog'
import { EntitySelector } from '../_components/Selectors'
import type { ActionTarget } from './BlockActions'

type ActionProps = {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}

function oneYearFromNow() {
  const date = new Date()
  date.setFullYear(date.getFullYear() + 1)
  return date.toISOString()
}

/** Grant credits: `POST /v1/admin/credits`. */
export function CreditAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const [teamId, setTeamId] = useState(target.organizationId ?? '')
  const [amount, setAmount] = useState(search.amount ?? '')
  const [expiration, setExpiration] = useState<string | null>(
    search.expiration ?? oneYearFromNow(),
  )
  const [reason, setReason] = useState(search.reason ?? '')
  const credits = Number(amount)
  const valid =
    !!teamId.trim() &&
    Number.isFinite(credits) &&
    credits >= 0.01 &&
    credits <= 1_000_000 &&
    !!expiration

  const mutation = useMutation({
    mutationFn: () =>
      sdk.forAdmin().createCredit({
        teamId: teamId.trim(),
        credits,
        expiration: expiration!,
        reason: reason.trim() || undefined,
      }),
    onSuccess: async () => {
      toast.success(`${formatAmount(credits)} in credits granted`)
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Grant credits"
      description="Credits pay the organization's invoices until they run out or expire. The plan must support credits."
      confirmLabel={valid ? `Grant ${formatAmount(credits)}` : 'Grant'}
      pending={mutation.isPending}
      disabled={!valid}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: 'credit', amount, expiration: expiration ?? undefined, reason }}
    >
      {target.organizationId ? (
        <Subject label="Organization">{target.organizationId}</Subject>
      ) : (
        <Field label="Organization" htmlFor="credit-team">
          <EntitySelector
            id="credit-team"
            kind="organization"
            value={teamId.trim() || undefined}
            onChange={(entity) => setTeamId(entity?.id ?? '')}
          />
        </Field>
      )}
      <Field label="Amount (USD)" htmlFor="credit-amount" hint="From 0.01 to 1,000,000.">
        <Input
          id="credit-amount"
          type="number"
          inputMode="decimal"
          min={0.01}
          max={1000000}
          step={0.01}
          value={amount}
          onChange={(e) => setAmount(e.target.value)}
          className="h-9 text-[13px] tabular-nums"
          autoFocus
        />
      </Field>
      <Field label="Expires">
        <DateTimePicker value={expiration} onChange={setExpiration} min={new Date()} />
      </Field>
      <Field label="Reason" htmlFor="credit-reason">
        <Textarea
          id="credit-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
          placeholder="Support ticket, campaign or incident"
        />
      </Field>
    </ActionDialog>
  )
}

/** Move an organization to another plan: `PATCH /v1/admin/organizations/:id/plan`. */
export function PlanAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const organizationId = target.organizationId ?? ''
  const organization = useQuery(adminOrganizationQueryOptions(organizationId))
  const plans = useQuery(billingPlansQueryOptions())
  const options = useMemo(() => {
    const list: { value: string; label: string }[] = [...KNOWN_PLANS]
    for (const plan of Object.values(plans.data?.plans ?? {})) {
      if (plan.$id === 'tier-2-trial') continue
      if (!list.some((item) => item.value === plan.$id)) {
        list.push({ value: plan.$id, label: plan.name || plan.$id })
      }
    }
    return list.map((item) => ({ ...item, label: `${item.label} (${item.value})` }))
  }, [plans.data])
  const [billingPlan, setBillingPlan] = useState(search.billingPlan ?? '')
  const [effective, setEffective] = useState<PlanEffective>(
    isOneOf(search.effective, PLAN_EFFECTIVE) ? search.effective : PlanEffective.Now,
  )
  const current = organization.data?.billingPlan

  const mutation = useMutation({
    mutationFn: () =>
      sdk.forAdmin().updateOrganizationPlan({
        organizationId,
        billingPlan: billingPlan.trim(),
        effective,
      }),
    onSuccess: async () => {
      toast.success(
        effective === PlanEffective.Nextcycle
          ? 'Plan change scheduled for the next billing cycle'
          : 'Plan changed',
      )
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Change plan"
      description="Moves the organization to another plan without collecting a payment or checking the new plan's limits. A next-cycle change only works for downgrades."
      confirmLabel="Change plan"
      pending={mutation.isPending}
      disabled={!organizationId || !billingPlan.trim() || billingPlan === current}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: 'plan', billingPlan, effective }}
    >
      <Subject label="Current plan">
        {current ? <PlanBadge plan={current} /> : '—'}
      </Subject>
      <Field label="New plan" htmlFor="plan-id">
        <OptionSelect
          id="plan-id"
          value={isOneOf(billingPlan, options) ? billingPlan : ''}
          onChange={setBillingPlan}
          options={options}
          placeholder="Select a plan"
        />
      </Field>
      <Field label="Plan ID" htmlFor="plan-custom" hint="Or type any plan ID, such as a custom plan.">
        <Input
          id="plan-custom"
          value={billingPlan}
          onChange={(e) => setBillingPlan(e.target.value)}
          className="h-9 font-mono text-[13px]"
        />
      </Field>
      <Field label="Effective" htmlFor="plan-effective">
        <OptionSelect id="plan-effective" value={effective} onChange={setEffective} options={PLAN_EFFECTIVE} />
      </Field>
    </ActionDialog>
  )
}

/** Refund an invoice in full or in part: `POST /v1/admin/invoices/:id/refunds`. */
export function RefundAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const organizationId = target.organizationId
  const [invoiceId, setInvoiceId] = useState(search.invoiceId ?? '')
  const [amount, setAmount] = useState(search.amount ?? '')
  const [reason, setReason] = useState(search.reason ?? '')
  const invoices = useQuery({
    queryKey: ['admin', 'organization', organizationId, 'refundable-invoices'],
    queryFn: () =>
      sdk.forAdmin().listInvoices({
        queries: [
          Query.equal('teamId', [organizationId!]),
          Query.orderDesc('$createdAt'),
          Query.limit(25),
        ],
      }),
    enabled: !!organizationId && !search.invoiceId,
  })
  const invoice = useQuery(adminInvoiceQueryOptions(invoiceId.trim()))
  const refund = amount.trim() === '' ? 0 : Number(amount)
  const amountValid = Number.isFinite(refund) && refund >= 0
  const invoiceOptions = (invoices.data?.invoices ?? []).map((item) => ({
    value: item.$id,
    label: `${new Date(item.$createdAt).toLocaleDateString()} · ${formatAmount(item.grossAmount, item.currency)} · ${item.status}`,
  }))

  const mutation = useMutation({
    mutationFn: () =>
      sdk.forAdmin().createInvoiceRefund({
        invoiceId: invoiceId.trim(),
        amount: refund > 0 ? refund : undefined,
        reason: reason.trim() || undefined,
      }),
    onSuccess: async () => {
      toast.success('Refund issued')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Refund invoice"
      description="Refunds the invoice's payment through the payment provider. Leave the amount empty to refund what is left."
      confirmLabel={refund > 0 ? `Refund ${formatAmount(refund, invoice.data?.currency)}` : 'Refund the rest'}
      destructive
      pending={mutation.isPending}
      disabled={!invoiceId.trim() || !amountValid}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: 'refund', invoiceId, amount, reason }}
    >
      {invoiceOptions.length > 0 ? (
        <Field label="Invoice" htmlFor="refund-invoice-pick">
          <OptionSelect
            id="refund-invoice-pick"
            value={isOneOf(invoiceId, invoiceOptions) ? invoiceId : ''}
            onChange={setInvoiceId}
            options={invoiceOptions}
            placeholder="Select an invoice"
          />
        </Field>
      ) : null}
      <Field label="Invoice ID" htmlFor="refund-invoice">
        <Input
          id="refund-invoice"
          value={invoiceId}
          onChange={(e) => setInvoiceId(e.target.value)}
          className="h-9 font-mono text-[13px]"
        />
      </Field>
      {invoice.data ? (
        <Subject label={`Invoice · ${invoice.data.status}`}>
          {formatAmount(invoice.data.grossAmount, invoice.data.currency)} for{' '}
          {new Date(invoice.data.from).toLocaleDateString()} to{' '}
          {new Date(invoice.data.to).toLocaleDateString()}
        </Subject>
      ) : null}
      <Field label="Amount" htmlFor="refund-amount" hint="Empty or 0 refunds the rest of the payment.">
        <Input
          id="refund-amount"
          type="number"
          inputMode="decimal"
          min={0}
          step={0.01}
          value={amount}
          onChange={(e) => setAmount(e.target.value)}
          className="h-9 text-[13px] tabular-nums"
        />
      </Field>
      <Field label="Reason" htmlFor="refund-reason">
        <Textarea
          id="refund-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
        />
      </Field>
    </ActionDialog>
  )
}

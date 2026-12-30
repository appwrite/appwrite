import { useMutation, useQuery } from '@tanstack/react-query'
import { CreditStatus, type Models } from '@appwrite.io/console'
import { useNavigate } from '@tanstack/react-router'
import {
  Ban,
  Building2,
  CircleAlert,
  CircleCheck,
  CircleOff,
  CreditCard,
  Download,
  Receipt,
  Undo2,
  Wallet,
} from 'lucide-react'
import { toast } from 'sonner'
import { adminEntityPath } from '@/lib/admin/entities'
import { isCancellableInvoice } from '@/lib/admin/labels'
import { sdk } from '@/lib/appwrite/sdk'
import { toResourceUrl } from '@/lib/appwrite/admin-resource-url'
import {
  adminCreditsQueryOptions,
  adminInvoicesQueryOptions,
  adminPaymentsQueryOptions,
  useAdminRefresh,
  type AdminCreditFilters,
  type AdminInvoiceFilters,
  type AdminPaymentFilters,
} from '@/lib/react-query/hooks/admin'
import { toastActionError } from '../actions/ActionDialog'
import { AdminTable, useAdminPaging, type AdminColumn } from './AdminTable'
import {
  BalanceCell,
  EntityLink,
  ExpiryCell,
  IdCell,
  Money,
  Stacked,
  StatusBadge,
  useAdminNames,
  When,
} from './Cells'
import type { AdminMenuItem } from './RowMenu'
import { useAdminSearch } from './use-admin-search'

function organizationColumn<T extends { teamId: string }>(
  names: ReturnType<typeof useAdminNames>,
): AdminColumn<T> {
  return {
    key: 'organization',
    header: 'Organization',
    cell: (row) => (
      <EntityLink
        entity={{
          kind: 'organization',
          id: row.teamId,
          name: names.organization(row.teamId),
          blocked: names.blocked.organization(row.teamId),
        }}
        withIcon
      />
    ),
  }
}

const UNPAID = new Set(['pending', 'failed', 'due', 'overdue'])

/** An unpaid invoice past its due date is overdue, and says so. */
function DueCell({ invoice }: { invoice: Models.Invoice }) {
  const overdue =
    UNPAID.has(invoice.status) &&
    !!invoice.dueAt &&
    new Date(invoice.dueAt).getTime() < Date.now()
  if (!overdue) return <When date={invoice.dueAt} />
  return (
    <span className="inline-flex items-center gap-1.5 text-red-600 dark:text-red-400">
      <CircleAlert className="h-3.5 w-3.5 shrink-0" />
      <When date={invoice.dueAt} />
    </span>
  )
}

/** The organization a billing row belongs to, opened on its section. */
function organizationTab(
  navigate: ReturnType<typeof useNavigate>,
  teamId: string,
  section: string,
): AdminMenuItem {
  return {
    label: 'Organization',
    icon: Building2,
    onSelect: () =>
      void navigate({ href: adminEntityPath({ kind: 'organization', id: teamId }, { section }) }),
  }
}

function ErrorLine({ message }: { message: string | undefined }) {
  if (!message) return null
  return (
    <p
      className="mt-1 max-w-[220px] truncate text-[12px] text-red-600 dark:text-red-400"
      title={message}
    >
      {message}
    </p>
  )
}

function period(from: string, to: string) {
  const format = (value: string) =>
    new Date(value).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })
  return `${format(from)} – ${format(to)}`
}

/** Credits: balance against the amount granted; active ones can be disabled. */
export function CreditsTable({
  filters,
  hideOrganization,
}: {
  filters: AdminCreditFilters
  hideOrganization?: boolean
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminCreditsQueryOptions(filters, paging))
  const navigate = useNavigate()
  const names = useAdminNames({
    organizations: hideOrganization ? [] : (query.data?.items ?? []).map((row) => row.teamId),
  })
  const refresh = useAdminRefresh()
  const status = useMutation({
    mutationFn: (args: { creditId: string; status: CreditStatus }) =>
      sdk.forAdmin().updateCreditStatus(args),
    onSuccess: async (_, args) => {
      toast.success(args.status === CreditStatus.Active ? 'Credit enabled' : 'Credit disabled')
      await refresh()
    },
    onError: toastActionError,
  })

  const columns: AdminColumn<Models.Credit>[] = [
    ...(hideOrganization ? [] : [organizationColumn<Models.Credit>(names)]),
    {
      key: 'balance',
      header: 'Balance',
      cell: (c) => <BalanceCell balance={c.credits} total={c.total} />,
    },
    {
      key: 'source',
      header: 'Source',
      cell: (c) =>
        c.couponId.startsWith('manual:') ? (
          <Stacked primary="Granted by staff" secondary={c.couponId.slice('manual:'.length)} />
        ) : (
          <Stacked primary="Coupon" secondary={c.couponId || '—'} />
        ),
    },
    { key: 'status', header: 'Status', cell: (c) => <StatusBadge status={c.status} /> },
    { key: 'expires', header: 'Expires', cell: (c) => <ExpiryCell date={c.expiration} /> },
    { key: 'created', header: 'Added', cell: (c) => <When date={c.$createdAt} /> },
  ]

  return (
    <AdminTable
      query={query}
      paging={paging}
      onPagingChange={setPaging}
      itemLabel="credits"
      emptyIcon={Wallet}
      columns={columns}
      emptyTitle="No credits"
      emptyDescription="Credits granted to organizations appear here."
      rowMenu={(c) => ({
        noun: 'credit',
        tabs: [organizationTab(navigate, c.teamId, 'credits')],
        actions:
          c.status === 'expired'
            ? []
            : [
                c.status === CreditStatus.Active
                  ? {
                      label: 'Disable',
                      icon: CircleOff,
                      disabled: status.isPending,
                      onSelect: () => status.mutate({ creditId: c.$id, status: CreditStatus.Disabled }),
                    }
                  : {
                      label: 'Enable',
                      icon: CircleCheck,
                      disabled: status.isPending,
                      onSelect: () => status.mutate({ creditId: c.$id, status: CreditStatus.Active }),
                    },
              ],
        copy: {
          id: c.$id,
          values: [{ label: 'organization ID', value: c.teamId }],
          json: () => c,
        },
      })}
    />
  )
}

async function openInvoicePdf(invoiceId: string) {
  try {
    const url = toResourceUrl(await sdk.forAdmin().getInvoiceDownload({ invoiceId }))
    window.open(url, '_blank', 'noopener,noreferrer')
  } catch (error) {
    toastActionError(error)
  }
}

/** Invoices with download, cancel and refund. */
export function InvoicesTable({
  filters,
  hideOrganization,
}: {
  filters: AdminInvoiceFilters
  hideOrganization?: boolean
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminInvoicesQueryOptions(filters, paging))
  const navigate = useNavigate()
  const names = useAdminNames({
    organizations: hideOrganization ? [] : (query.data?.items ?? []).map((row) => row.teamId),
  })
  const { openAction } = useAdminSearch()

  const columns: AdminColumn<Models.Invoice>[] = [
    {
      key: 'period',
      header: 'Period',
      cell: (i) => <Stacked primary={period(i.from, i.to)} secondary={i.$id} />,
    },
    ...(hideOrganization ? [] : [organizationColumn<Models.Invoice>(names)]),
    { key: 'amount', header: 'Amount', cell: (i) => <Money amount={i.grossAmount} currency={i.currency} /> },
    { key: 'credits', header: 'Credits used', cell: (i) => <Money amount={i.creditsUsed} currency={i.currency} /> },
    {
      key: 'status',
      header: 'Status',
      cell: (i) => (
        <div className="min-w-0">
          <StatusBadge status={i.status} />
          <ErrorLine message={i.lastError ?? undefined} />
        </div>
      ),
    },
    { key: 'due', header: 'Due', cell: (i) => <DueCell invoice={i} /> },
  ]

  return (
    <AdminTable
      query={query}
      paging={paging}
      onPagingChange={setPaging}
      itemLabel="invoices"
      emptyIcon={Receipt}
      columns={columns}
      emptyTitle="No invoices"
      emptyDescription="Nothing matches these filters."
      rowMenu={(i) => ({
        noun: 'invoice',
        tabs: [organizationTab(navigate, i.teamId, 'invoices')],
        actions: [{ label: 'Download PDF', icon: Download, onSelect: () => void openInvoicePdf(i.$id) }],
        copy: {
          id: i.$id,
          values: [{ label: 'organization ID', value: i.teamId }],
          json: () => i,
        },
        last: [
          ...(isCancellableInvoice(i)
            ? [{ label: 'Cancel invoice', icon: Ban, onSelect: () => openAction('cancel', { invoiceId: i.$id }) }]
            : []),
          { label: 'Refund', icon: Undo2, onSelect: () => openAction('refund', { invoiceId: i.$id }) },
        ],
      })}
    />
  )
}

/** Payments, each refundable through its invoice. */
export function PaymentsTable({
  filters,
  hideOrganization,
}: {
  filters: AdminPaymentFilters
  hideOrganization?: boolean
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminPaymentsQueryOptions(filters, paging))
  const navigate = useNavigate()
  const names = useAdminNames({
    organizations: hideOrganization ? [] : (query.data?.items ?? []).map((row) => row.teamId),
  })
  const { openAction } = useAdminSearch()

  const columns: AdminColumn<Models.Payment>[] = [
    {
      key: 'payment',
      header: 'Amount',
      cell: (p) => (
        <Stacked
          primary={<Money amount={p.amount} currency={p.currency} />}
          secondary={p.providerPaymentId || p.$id}
        />
      ),
    },
    ...(hideOrganization ? [] : [organizationColumn<Models.Payment>(names)]),
    {
      key: 'status',
      header: 'Status',
      cell: (p) => (
        <div className="min-w-0">
          <StatusBadge status={p.status} />
          <ErrorLine message={p.lastError ?? undefined} />
        </div>
      ),
    },
    { key: 'invoice', header: 'Invoice', cell: (p) => <IdCell id={p.invoiceId} /> },
    { key: 'date', header: 'Date', cell: (p) => <When date={p.date || p.$createdAt} /> },
  ]

  return (
    <AdminTable
      query={query}
      paging={paging}
      onPagingChange={setPaging}
      itemLabel="payments"
      emptyIcon={CreditCard}
      columns={columns}
      emptyTitle="No payments"
      emptyDescription="Nothing matches these filters."
      rowMenu={(p) => ({
        noun: 'payment',
        tabs: [organizationTab(navigate, p.teamId, 'payments')],
        actions: p.invoiceId
          ? [{ label: 'Download invoice', icon: Download, onSelect: () => void openInvoicePdf(p.invoiceId) }]
          : [],
        copy: {
          id: p.$id,
          values: [
            { label: 'invoice ID', value: p.invoiceId },
            { label: 'organization ID', value: p.teamId },
          ],
          json: () => p,
        },
        last: p.invoiceId
          ? [{ label: 'Refund invoice', icon: Undo2, onSelect: () => openAction('refund', { invoiceId: p.invoiceId }) }]
          : [],
      })}
    />
  )
}

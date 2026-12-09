import { useMutation, useQuery } from '@tanstack/react-query'
import { CreditStatus, type Models } from '@appwrite.io/console'
import { CreditCard, MoreHorizontal, Receipt, Wallet } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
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
  EntityLink,
  IdCell,
  Money,
  Stacked,
  StatusBadge,
  useAdminNames,
  When,
} from './Cells'
import { useAdminSearch } from './use-admin-search'

function organizationColumn<T extends { teamId: string }>(
  name: (id: string) => string | undefined,
): AdminColumn<T> {
  return {
    key: 'organization',
    header: 'Organization',
    cell: (row) => (
      <EntityLink
        entity={{ kind: 'organization', id: row.teamId, name: name(row.teamId) }}
      />
    ),
  }
}

function RowMenu({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="icon" className="h-8 w-8" aria-label={label}>
          <MoreHorizontal className="h-4 w-4" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-48">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  )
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
    ...(hideOrganization ? [] : [organizationColumn<Models.Credit>(names.organization)]),
    { key: 'balance', header: 'Balance', cell: (c) => <Money amount={c.credits} /> },
    { key: 'granted', header: 'Granted', cell: (c) => <Money amount={c.total} /> },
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
    { key: 'expires', header: 'Expires', cell: (c) => <When date={c.expiration} /> },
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
      rowActions={(c) =>
        c.status === 'expired' ? null : (
          <RowMenu label="Credit actions">
            <DropdownMenuItem
              disabled={status.isPending}
              variant={c.status === CreditStatus.Active ? 'destructive' : 'default'}
              onSelect={() =>
                status.mutate({
                  creditId: c.$id,
                  status:
                    c.status === CreditStatus.Active
                      ? CreditStatus.Disabled
                      : CreditStatus.Active,
                })
              }
            >
              {c.status === CreditStatus.Active ? 'Disable credit' : 'Enable credit'}
            </DropdownMenuItem>
          </RowMenu>
        )
      }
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

/** Invoices with download and refund. */
export function InvoicesTable({
  filters,
  hideOrganization,
}: {
  filters: AdminInvoiceFilters
  hideOrganization?: boolean
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminInvoicesQueryOptions(filters, paging))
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
    ...(hideOrganization ? [] : [organizationColumn<Models.Invoice>(names.organization)]),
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
    { key: 'due', header: 'Due', cell: (i) => <When date={i.dueAt} /> },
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
      rowActions={(i) => (
        <RowMenu label="Invoice actions">
          <DropdownMenuItem onSelect={() => void openInvoicePdf(i.$id)}>
            Download PDF
          </DropdownMenuItem>
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => openAction('refund', { invoiceId: i.$id })}
          >
            Refund invoice
          </DropdownMenuItem>
        </RowMenu>
      )}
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
    ...(hideOrganization ? [] : [organizationColumn<Models.Payment>(names.organization)]),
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
      rowActions={(p) =>
        p.invoiceId ? (
          <RowMenu label="Payment actions">
            <DropdownMenuItem onSelect={() => void openInvoicePdf(p.invoiceId)}>
              Download invoice
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onSelect={() => openAction('refund', { invoiceId: p.invoiceId })}
            >
              Refund invoice
            </DropdownMenuItem>
          </RowMenu>
        ) : null
      }
    />
  )
}

import { useInfiniteQuery, useMutation } from '@tanstack/react-query'
import { CreditStatus, type Models } from '@appwrite.io/console'
import { MoreHorizontal } from 'lucide-react'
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
import { AdminTable, type AdminColumn } from './AdminTable'
import { EntityLink, IdCell, Money, StatusBadge, When } from './Cells'
import { useAdminSearch } from './use-admin-search'

function organizationColumn<T extends { teamId: string }>(): AdminColumn<T> {
  return {
    key: 'organization',
    header: 'Organization',
    cell: (row) => <EntityLink entity={{ kind: 'organization', id: row.teamId }} />,
  }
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
  const query = useInfiniteQuery(adminCreditsQueryOptions(filters))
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
    ...(hideOrganization ? [] : [organizationColumn<Models.Credit>()]),
    { key: 'balance', header: 'Balance', cell: (c) => <Money amount={c.credits} /> },
    { key: 'granted', header: 'Granted', cell: (c) => <Money amount={c.total} /> },
    {
      key: 'source',
      header: 'Source',
      cell: (c) => (
        <span className="font-mono text-[12px] text-muted-foreground">
          {c.couponId.startsWith('manual:') ? 'Manual' : c.couponId || '—'}
        </span>
      ),
    },
    { key: 'status', header: 'Status', cell: (c) => <StatusBadge status={c.status} /> },
    { key: 'expires', header: 'Expires', cell: (c) => <When date={c.expiration} /> },
    { key: 'created', header: 'Added', cell: (c) => <When date={c.$createdAt} /> },
  ]

  return (
    <AdminTable
      query={query}
      columns={columns}
      emptyTitle="No credits"
      emptyDescription="Credits granted to organizations appear here."
      rowActions={(c) =>
        c.status === 'expired' ? null : (
          <Button
            size="sm"
            variant="outline"
            className="h-8 text-[13px]"
            disabled={status.isPending}
            onClick={() =>
              status.mutate({
                creditId: c.$id,
                status: c.status === CreditStatus.Active ? CreditStatus.Disabled : CreditStatus.Active,
              })
            }
          >
            {c.status === CreditStatus.Active ? 'Disable' : 'Enable'}
          </Button>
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
  const query = useInfiniteQuery(adminInvoicesQueryOptions(filters))
  const { openAction } = useAdminSearch()

  const columns: AdminColumn<Models.Invoice>[] = [
    {
      key: 'period',
      header: 'Period',
      cell: (i) => (
        <div className="min-w-0">
          <p className="text-[13px] text-foreground">{period(i.from, i.to)}</p>
          <p className="truncate font-mono text-[12px] text-muted-foreground">{i.$id}</p>
        </div>
      ),
    },
    ...(hideOrganization ? [] : [organizationColumn<Models.Invoice>()]),
    { key: 'amount', header: 'Amount', cell: (i) => <Money amount={i.grossAmount} currency={i.currency} /> },
    { key: 'credits', header: 'Credits used', cell: (i) => <Money amount={i.creditsUsed} currency={i.currency} /> },
    {
      key: 'status',
      header: 'Status',
      cell: (i) => (
        <div className="min-w-0">
          <StatusBadge status={i.status} />
          {i.lastError ? (
            <p className="mt-1 max-w-[220px] truncate text-[12px] text-red-600 dark:text-red-400" title={i.lastError}>
              {i.lastError}
            </p>
          ) : null}
        </div>
      ),
    },
    { key: 'due', header: 'Due', cell: (i) => <When date={i.dueAt} /> },
  ]

  return (
    <AdminTable
      query={query}
      columns={columns}
      emptyTitle="No invoices"
      rowActions={(i) => (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon" className="h-8 w-8" aria-label="Invoice actions">
              <MoreHorizontal className="h-4 w-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-44">
            <DropdownMenuItem onSelect={() => void openInvoicePdf(i.$id)}>
              Download PDF
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onSelect={() => openAction('refund', { invoiceId: i.$id })}
            >
              Refund
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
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
  const query = useInfiniteQuery(adminPaymentsQueryOptions(filters))
  const { openAction } = useAdminSearch()

  const columns: AdminColumn<Models.Payment>[] = [
    {
      key: 'payment',
      header: 'Payment',
      cell: (p) => (
        <div className="min-w-0">
          <IdCell id={p.$id} />
          {p.providerPaymentId ? (
            <p className="mt-1 truncate font-mono text-[11px] text-muted-foreground">{p.providerPaymentId}</p>
          ) : null}
        </div>
      ),
    },
    ...(hideOrganization ? [] : [organizationColumn<Models.Payment>()]),
    { key: 'amount', header: 'Amount', cell: (p) => <Money amount={p.amount} currency={p.currency} /> },
    {
      key: 'status',
      header: 'Status',
      cell: (p) => (
        <div className="min-w-0">
          <StatusBadge status={p.status} />
          {p.lastError ? (
            <p className="mt-1 max-w-[220px] truncate text-[12px] text-red-600 dark:text-red-400" title={p.lastError}>
              {p.lastError}
            </p>
          ) : null}
        </div>
      ),
    },
    { key: 'invoice', header: 'Invoice', cell: (p) => <IdCell id={p.invoiceId} /> },
    { key: 'date', header: 'Date', cell: (p) => <When date={p.date || p.$createdAt} /> },
  ]

  return (
    <AdminTable
      query={query}
      columns={columns}
      emptyTitle="No payments"
      rowActions={(p) =>
        p.invoiceId ? (
          <Button
            size="sm"
            variant="outline"
            className="h-8 text-[13px]"
            onClick={() => openAction('refund', { invoiceId: p.invoiceId })}
          >
            Refund
          </Button>
        ) : null
      }
    />
  )
}

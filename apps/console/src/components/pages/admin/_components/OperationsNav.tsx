import type { ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Query } from '@appwrite.io/console'
import { useLocation, useNavigate } from '@tanstack/react-router'
import {
  CreditCard,
  DatabaseZap,
  LayoutDashboard,
  Link2,
  Receipt,
  Shield,
  ShieldAlert,
  ShieldBan,
  UsersRound,
  Wallet,
} from 'lucide-react'
import {
  adminCountQueryOptions,
  adminQueueCountQueryOptions,
  adminSince,
} from '@/lib/react-query/hooks/admin'
import { CountChip, NavGroup, NavItem, PaneTitleRow } from './Pane'

const GROUPS = [
  {
    label: 'Trust and safety',
    items: [
      { to: '/admin/threats', label: 'Threats', icon: ShieldAlert },
      { to: '/admin/blocks', label: 'Blocks', icon: ShieldBan },
      { to: '/admin/firewall', label: 'Firewall', icon: Shield },
    ],
  },
  {
    label: 'Billing',
    items: [
      { to: '/admin/credits', label: 'Credits', icon: Wallet },
      { to: '/admin/invoices', label: 'Invoices', icon: Receipt },
      { to: '/admin/payments', label: 'Payments', icon: CreditCard },
    ],
  },
  {
    label: 'Platform',
    items: [
      { to: '/admin/cache', label: 'Cache', icon: DatabaseZap },
      { to: '/admin/links', label: 'Links', icon: Link2 },
      { to: '/admin/staff', label: 'Staff', icon: UsersRound },
    ],
  },
] as const

/**
 * Operations column: the dashboard, then the queues and the platform pages.
 * Failed payments of the last week count on Payments.
 */
export function OperationsNav() {
  const navigate = useNavigate()
  const pathname = useLocation({ select: (location) => location.pathname })
  const openThreats = useQuery(
    adminQueueCountQueryOptions('threats', { status: 'open' }),
  )
  const failedPayments = useQuery(
    adminCountQueryOptions('payments', [
      Query.equal('status', ['failed']),
      Query.greaterThanEqual('$createdAt', adminSince(7)),
    ]),
  )
  const chips: Record<string, ReactNode> = {
    '/admin/threats': <CountChip value={openThreats.data} tone="emphasis" />,
    '/admin/payments': <CountChip value={failedPayments.data} />,
  }

  return (
    <>
      <PaneTitleRow title="Operations" />
      <nav
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-3"
        aria-label="Operations"
      >
        {/* The dashboard covers every group, so it sits above them. */}
        <NavItem
          icon={LayoutDashboard}
          label="Dashboard"
          active={pathname === '/admin' || pathname === '/admin/'}
          onClick={() => void navigate({ to: '/admin' })}
        />
        {GROUPS.map((group) => (
          <NavGroup key={group.label} label={group.label}>
            {group.items.map((item) => (
              <NavItem
                key={item.to}
                icon={item.icon}
                label={item.label}
                active={pathname.startsWith(item.to)}
                onClick={() => void navigate({ to: item.to })}
                trailing={chips[item.to]}
              />
            ))}
          </NavGroup>
        ))}
      </nav>
    </>
  )
}

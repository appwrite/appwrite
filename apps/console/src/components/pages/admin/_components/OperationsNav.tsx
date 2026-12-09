import { useQuery } from '@tanstack/react-query'
import { useLocation, useNavigate } from '@tanstack/react-router'
import {
  CreditCard,
  DatabaseZap,
  Gauge,
  Receipt,
  ShieldAlert,
  ShieldBan,
  UsersRound,
  Wallet,
} from 'lucide-react'
import { adminQueueCountQueryOptions } from '@/lib/react-query/hooks/admin'
import { CountChip, NavGroup, NavItem, PaneTitleRow } from './Pane'

const GROUPS = [
  {
    label: 'Trust and safety',
    items: [
      { to: '/admin', label: 'Overview', icon: Gauge },
      { to: '/admin/threats', label: 'Threats', icon: ShieldAlert },
      { to: '/admin/blocks', label: 'Blocks', icon: ShieldBan },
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
      { to: '/admin/staff', label: 'Staff', icon: UsersRound },
    ],
  },
] as const

/** Operations column: the queues and staff, beside the open one. */
export function OperationsNav() {
  const navigate = useNavigate()
  const pathname = useLocation({ select: (location) => location.pathname })
  const openThreats = useQuery(
    adminQueueCountQueryOptions('threats', { status: 'open' }),
  )

  return (
    <>
      <PaneTitleRow title="Operations" />
      <nav
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-3"
        aria-label="Operations"
      >
        {GROUPS.map((group) => (
          <NavGroup key={group.label} label={group.label}>
            {group.items.map((item) => (
              <NavItem
                key={item.to}
                icon={item.icon}
                label={item.label}
                active={
                  item.to === '/admin'
                    ? pathname === '/admin' || pathname === '/admin/'
                    : pathname.startsWith(item.to)
                }
                onClick={() => void navigate({ to: item.to })}
                trailing={
                  item.to === '/admin/threats' ? (
                    <CountChip value={openThreats.data} />
                  ) : undefined
                }
              />
            ))}
          </NavGroup>
        ))}
      </nav>
    </>
  )
}

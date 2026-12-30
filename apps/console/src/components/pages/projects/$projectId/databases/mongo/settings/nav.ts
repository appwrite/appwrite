import {
  CalendarClock,
  Cpu,
  Globe,
  HardDrive,
  History,
  Settings,
  ShieldCheck,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'

export type MongoDatabaseSettingsPathSuffix =
  | ''
  | 'compute'
  | 'replication'
  | 'network'
  | 'pitr'
  | 'storage'
  | 'maintenance'

export type MongoDatabaseSettingsNavItem = {
  id: string
  label: string
  pathSuffix: MongoDatabaseSettingsPathSuffix
  icon: LucideIcon
  keywords: string[]
}

export const MONGO_DATABASE_SETTINGS_NAV: MongoDatabaseSettingsNavItem[] = [
  {
    id: 'general',
    label: 'General',
    pathSuffix: '',
    icon: Settings,
    keywords: [
      'general',
      'name',
      'identity',
      'status',
      'paused',
      'running',
      'details',
      'id',
      'endpoint',
      'host',
      'port',
      'connection string',
      'created',
      'updated',
      'version',
      'upgrade',
      'feature compatibility',
      'fcv',
      'delete',
      'remove',
      'destroy',
      'danger',
    ],
  },
  {
    id: 'compute',
    label: 'Compute',
    pathSuffix: 'compute',
    icon: Cpu,
    keywords: [
      'compute',
      'tier',
      'specification',
      'cpu',
      'memory',
      'connections',
      'upgrade',
      'vcpu',
      'price',
    ],
  },
  {
    id: 'replication',
    label: 'Replication',
    pathSuffix: 'replication',
    icon: ShieldCheck,
    keywords: [
      'replication',
      'replica set',
      'replica',
      'replicas',
      'secondary',
      'secondaries',
      'members',
      'primary',
      'failover',
      'election',
      'step down',
      'promote',
      'write concern',
      'majority',
      'sync',
      'async',
      'quorum',
      'ha',
    ],
  },
  {
    id: 'network',
    label: 'Network',
    pathSuffix: 'network',
    icon: Globe,
    keywords: [
      'network',
      'ip',
      'allowlist',
      'cidr',
      'idle',
      'timeout',
      'maxidletimems',
      'firewall',
      'access',
    ],
  },
  {
    id: 'pitr',
    label: 'PITR',
    pathSuffix: 'pitr',
    icon: History,
    keywords: [
      'pitr',
      'point in time',
      'point-in-time',
      'recovery',
      'oplog',
      'retention',
      'restore',
    ],
  },
  {
    id: 'storage',
    label: 'Storage',
    pathSuffix: 'storage',
    icon: HardDrive,
    keywords: [
      'storage',
      'disk',
      'autoscaling',
      'threshold',
      'gb',
      'expansion',
    ],
  },
  {
    id: 'maintenance',
    label: 'Maintenance',
    pathSuffix: 'maintenance',
    icon: CalendarClock,
    keywords: ['maintenance', 'window', 'upgrade', 'utc', 'schedule', 'weekly'],
  },
]

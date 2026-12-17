import type { SettingsCardIndexEntry } from '@/lib/settings-search'

/** Every settings card, so search can point at sections not yet mounted. */
export const MONGO_DATABASE_SETTINGS_CARD_INDEX: SettingsCardIndexEntry[] = [
  {
    sectionId: 'general',
    title: 'Name',
    keywords: ['rename', 'display', 'database name'],
  },
  {
    sectionId: 'general',
    title: 'Details',
    keywords: [
      'id',
      'endpoint',
      'host',
      'port',
      'created',
      'updated',
      'status',
      'paused',
    ],
  },
  {
    sectionId: 'general',
    title: 'Version',
    keywords: ['version', 'upgrade', 'mongodb', 'feature compatibility', 'fcv'],
  },
  {
    sectionId: 'general',
    title: 'Delete database',
    keywords: ['delete', 'remove', 'destroy', 'danger'],
  },
  {
    sectionId: 'compute',
    title: 'Compute tier',
    keywords: ['tier', 'cpu', 'memory', 'upgrade', 'specification', 'price'],
  },
  {
    sectionId: 'replication',
    title: 'Replica set',
    keywords: [
      'replica',
      'replicas',
      'secondary',
      'secondaries',
      'members',
      'topology',
    ],
  },
  {
    sectionId: 'replication',
    title: 'Primary member',
    keywords: ['primary', 'failover', 'election', 'step down', 'promote'],
  },
  {
    sectionId: 'replication',
    title: 'Write concern',
    keywords: [
      'write concern',
      'majority',
      'sync',
      'async',
      'quorum',
      'acknowledge',
    ],
  },
  {
    sectionId: 'network',
    title: 'Network',
    keywords: ['ip', 'allowlist', 'cidr', 'idle', 'timeout', 'maxidletimems'],
  },
  {
    sectionId: 'pitr',
    title: 'Point-in-time recovery (PITR)',
    keywords: [
      'pitr',
      'retention',
      'restore',
      'recovery',
      'oplog',
      'point in time',
    ],
  },
  {
    sectionId: 'pitr',
    title: 'Restore to a point in time',
    keywords: ['pitr', 'restore', 'recovery', 'timestamp', 'point in time'],
  },
  {
    sectionId: 'storage',
    title: 'Storage',
    keywords: ['autoscaling', 'disk', 'threshold', 'gb'],
  },
  {
    sectionId: 'maintenance',
    title: 'Maintenance window',
    keywords: ['window', 'utc', 'day', 'hour', 'upgrade', 'weekly', 'am', 'pm'],
  },
]

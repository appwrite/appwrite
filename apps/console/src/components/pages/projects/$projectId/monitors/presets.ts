/**
 * Starting points offered when a project has no monitors. Each fills the
 * create form; nothing is saved until the monitor is created.
 */

import { Cpu, Globe, HardDrive, Zap, type LucideIcon } from 'lucide-react'
import type { RuleForm } from './RuleFields'

export type AlertPreset = {
  id: string
  title: string
  description: string
  form: Partial<RuleForm>
}

export const PRESETS: AlertPreset[] = [
  {
    id: 'egress-spike',
    title: 'Egress spike',
    description: 'Outbound bandwidth above 10 GB in an hour.',
    form: {
      name: 'Egress spike',
      metric: 'network.outbound',
      comparator: 'greaterThan',
      threshold: 10,
      byteUnit: 'GB',
      window: 3600,
    },
  },
  {
    id: 'read-surge',
    title: 'Read surge',
    description: 'More than a million database reads in an hour.',
    form: {
      name: 'Read surge',
      metric: 'databases.operations.reads',
      comparator: 'greaterThan',
      threshold: 1_000_000,
      window: 3600,
    },
  },
  {
    id: 'storage-used',
    title: 'Storage used',
    description: 'Files, databases and deployments grow past 50 GB.',
    form: {
      name: 'Storage used',
      metric: 'storage',
      comparator: 'greaterThan',
      threshold: 50,
      byteUnit: 'GB',
    },
  },
  {
    id: 'webhook-failures',
    title: 'Webhook failures',
    description: 'More than 10 webhook deliveries fail in an hour.',
    form: {
      name: 'Webhook failures',
      metric: 'webhooks.events.failed',
      comparator: 'greaterThan',
      threshold: 10,
      window: 3600,
    },
  },
]

/**
 * Basic monitors a function or site page offers for itself. Usage presets
 * leave the threshold out, so the form suggests one from the resource's own
 * history; `uptime` checks the site's URL over HTTP.
 */
export type ResourcePreset = {
  id: string
  title: string
  description: string
  icon: LucideIcon
  form?: Partial<RuleForm>
  uptime?: boolean
}

const COMPUTE_PRESETS: ResourcePreset[] = [
  {
    id: 'executions',
    title: 'Execution spike',
    description: 'Executions in an hour pass a limit.',
    icon: Zap,
    form: { metric: 'executions', comparator: 'greaterThan', window: 3600 },
  },
  {
    id: 'compute',
    title: 'Compute usage',
    description: 'GB-hours in a day pass a limit.',
    icon: Cpu,
    form: {
      metric: 'executions.mbSeconds',
      comparator: 'greaterThan',
      window: 86400,
    },
  },
  {
    id: 'storage',
    title: 'Deployment storage',
    description: 'Deployments and builds grow past a size.',
    icon: HardDrive,
    form: { metric: 'storage', comparator: 'greaterThan' },
  },
]

export const RESOURCE_PRESETS: Record<'function' | 'site', ResourcePreset[]> = {
  function: COMPUTE_PRESETS,
  site: [
    {
      id: 'uptime',
      title: 'Uptime',
      description: 'Checks the site responds every minute.',
      icon: Globe,
      uptime: true,
    },
    ...COMPUTE_PRESETS,
  ],
}

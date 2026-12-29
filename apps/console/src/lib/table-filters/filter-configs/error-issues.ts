/**
 * Filter columns for the Errors issues list: the attributes `listIssues`
 * filters on, plus `environment`, which the list sends as its own parameter.
 */

import type { FilterColumn } from '../types'

export const errorIssuesFilterColumns: FilterColumn[] = [
  {
    id: 'status',
    title: 'Status',
    type: 'enum',
    format: 'enum',
    elements: [
      { value: 'unresolved', label: 'Unresolved' },
      { value: 'resolved', label: 'Resolved' },
      { value: 'ignored', label: 'Ignored' },
      { value: 'muted', label: 'Muted' },
    ],
    optional: false,
  },
  {
    id: 'level',
    title: 'Level',
    type: 'enum',
    format: 'enum',
    elements: [
      { value: 'fatal', label: 'Fatal' },
      { value: 'error', label: 'Error' },
      { value: 'warning', label: 'Warning' },
      { value: 'info', label: 'Info' },
      { value: 'debug', label: 'Debug' },
    ],
    optional: false,
  },
  {
    id: 'environment',
    title: 'Environment',
    type: 'string',
    allowedOperators: ['equal'],
  },
  {
    id: 'firstRelease',
    title: 'First release',
    type: 'string',
    allowedOperators: ['equal', 'notEqual'],
  },
  {
    id: 'lastRelease',
    title: 'Last release',
    type: 'string',
    allowedOperators: ['equal', 'notEqual'],
  },
]

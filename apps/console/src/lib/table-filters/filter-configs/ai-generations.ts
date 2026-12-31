/**
 * Predefined filter columns for the AI generations list.
 * Attributes match the server's `Queries\AIGenerations::ALLOWED_ATTRIBUTES`.
 * A field of some types only, such as `outputDuration`, is null on the others.
 */

import type { FilterColumn } from '../types'

const GENERATION_TYPE_ELEMENTS = [
  { value: 'text', label: 'Text' },
  { value: 'image', label: 'Image' },
  { value: 'speech', label: 'Speech' },
  { value: 'video', label: 'Video' },
]

const GENERATION_STATUS_ELEMENTS = [
  { value: 'completed', label: 'Completed' },
  { value: 'processing', label: 'Processing' },
  { value: 'failed', label: 'Failed' },
  { value: 'canceled', label: 'Canceled' },
]

const FINISH_REASON_ELEMENTS = [
  { value: 'stop', label: 'stop' },
  { value: 'length', label: 'length' },
  { value: 'toolCalls', label: 'toolCalls' },
  { value: 'contentFilter', label: 'contentFilter' },
  { value: 'other', label: 'other' },
]

// The labels of the repair badge (`REPAIR_STATUS_BADGES`), translated at render.
const REPAIR_STATUS_ELEMENTS = [
  { value: 'notNeeded', label: 'Not needed' },
  { value: 'repaired', label: 'Repaired' },
  { value: 'retried', label: 'Retried' },
  { value: 'failed', label: 'Failed' },
]

export const aiGenerationsFilterColumns: FilterColumn[] = [
  { id: '$id', title: '$id', type: 'string' },
  {
    id: 'type',
    title: 'Type',
    type: 'enum',
    format: 'enum',
    elements: GENERATION_TYPE_ELEMENTS,
    optional: false,
  },
  { id: 'model', title: 'Model', type: 'string' },
  {
    id: 'status',
    title: 'Status',
    type: 'enum',
    format: 'enum',
    elements: GENERATION_STATUS_ELEMENTS,
    optional: false,
  },
  { id: 'error', title: 'Error', type: 'string' },
  { id: 'async', title: 'Async', type: 'boolean' },
  { id: 'duration', title: 'Duration (seconds)', type: 'double' },
  { id: 'cost', title: 'Cost (USD)', type: 'double' },
  { id: 'apiKeyId', title: 'API key ID', type: 'string' },
  // An array: the API finds the generations it contains an ID in.
  {
    id: 'guardrailIds',
    title: 'Guardrail ID',
    type: 'string',
    allowedOperators: ['contains'],
  },
  { id: 'inputTokens', title: 'Input tokens', type: 'integer' },
  { id: 'outputTokens', title: 'Output tokens', type: 'integer' },
  { id: 'cacheReadTokens', title: 'Cache read tokens', type: 'integer' },
  { id: 'cacheWriteTokens', title: 'Cache write tokens', type: 'integer' },
  { id: 'reasoningTokens', title: 'Reasoning tokens', type: 'integer' },
  { id: 'inputCharacters', title: 'Input characters', type: 'integer' },
  { id: 'outputDuration', title: 'Output length (seconds)', type: 'double' },
  {
    id: 'finishReason',
    title: 'Finish reason',
    type: 'enum',
    format: 'enum',
    elements: FINISH_REASON_ELEMENTS,
    optional: true,
  },
  { id: 'repairs', title: 'JSON repairs', type: 'integer' },
  {
    id: 'repairStatus',
    title: 'JSON repair status',
    type: 'enum',
    format: 'enum',
    elements: REPAIR_STATUS_ELEMENTS,
    optional: true,
  },
  { id: 'streamed', title: 'Streamed', type: 'boolean' },
  {
    id: 'timeToFirstToken',
    title: 'Time to first token (seconds)',
    type: 'double',
  },
  { id: 'bucketId', title: 'Bucket ID', type: 'string' },
  { id: 'fileId', title: 'File ID', type: 'string' },
  { id: 'size', title: 'Image size', type: 'string' },
  { id: 'quality', title: 'Image quality', type: 'string' },
  { id: 'voice', title: 'Voice', type: 'string' },
  { id: 'format', title: 'Audio format', type: 'string' },
  { id: 'speed', title: 'Speech speed', type: 'double' },
  { id: 'seconds', title: 'Requested length (seconds)', type: 'integer' },
  { id: 'resolution', title: 'Resolution', type: 'string' },
  { id: 'aspectRatio', title: 'Aspect ratio', type: 'string' },
  { id: '$createdAt', title: '$createdAt', type: 'datetime' },
]

/**
 * JSON schemas a field of the create generation drawer can be filled with in
 * one click: the answer of a structured output, and the parameters of a tool.
 */

/** A schema and its name, English source copy translated at render. */
export type JsonSample = { label: string; schema: object }

/** Common parameters of a tool, one click away. */
export const AI_TOOL_PARAMETER_PRESETS: JsonSample[] = [
  { label: 'None', schema: { type: 'object', properties: {} } },
  {
    label: 'Search query',
    schema: {
      type: 'object',
      properties: {
        query: { type: 'string', description: 'What to search for.' },
      },
      required: ['query'],
    },
  },
  {
    label: 'City',
    schema: {
      type: 'object',
      properties: {
        city: { type: 'string', description: 'Name of the city.' },
      },
      required: ['city'],
    },
  },
  {
    label: 'ID',
    schema: {
      type: 'object',
      properties: {
        id: { type: 'string', description: 'ID of the record.' },
      },
      required: ['id'],
    },
  },
  {
    label: 'Coordinates',
    schema: {
      type: 'object',
      properties: {
        latitude: { type: 'number' },
        longitude: { type: 'number' },
      },
      required: ['latitude', 'longitude'],
    },
  },
]

/**
 * Common JSON schemas of an answer, one click away. Every object lists its
 * properties, as the API asks.
 */
export const AI_SCHEMA_SAMPLES: JsonSample[] = [
  {
    label: 'Sentiment',
    schema: {
      type: 'object',
      properties: {
        sentiment: {
          type: 'string',
          enum: ['positive', 'neutral', 'negative'],
        },
        confidence: { type: 'number' },
      },
      required: ['sentiment', 'confidence'],
    },
  },
  {
    label: 'Summary',
    schema: {
      type: 'object',
      properties: {
        title: { type: 'string' },
        summary: { type: 'string' },
        keywords: { type: 'array', items: { type: 'string' } },
      },
      required: ['title', 'summary', 'keywords'],
    },
  },
  {
    label: 'Contact',
    schema: {
      type: 'object',
      properties: {
        name: { type: 'string' },
        email: { type: 'string' },
        phone: { type: 'string' },
        company: { type: 'string' },
      },
      required: ['name'],
    },
  },
  {
    label: 'Yes or no',
    schema: {
      type: 'object',
      properties: {
        answer: { type: 'boolean' },
        reason: { type: 'string' },
      },
      required: ['answer', 'reason'],
    },
  },
  {
    label: 'List of items',
    schema: {
      type: 'object',
      properties: {
        items: {
          type: 'array',
          items: {
            type: 'object',
            properties: {
              name: { type: 'string' },
              quantity: { type: 'integer' },
              price: { type: 'number' },
            },
            required: ['name', 'quantity'],
          },
        },
      },
      required: ['items'],
    },
  },
]

/** A schema as a field shows it. */
export const formatJsonSample = (schema: object) =>
  JSON.stringify(schema, null, 2)

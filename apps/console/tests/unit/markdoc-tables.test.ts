import { describe, expect, test } from 'bun:test'
import { markdocToMarkdown } from '@/lib/seo/markdoc-to-markdown'

const PIPE_TABLE = '| Name | Value |\n| --- | --- |\n| `a` | 1 |'

describe('Markdoc tables in Markdown exports', () => {
  test('converts tables written with * cells', () => {
    expect(
      markdocToMarkdown(
        '{% table %}\n* Name\n* Value\n---\n* `a`\n* 1\n{% /table %}',
      ).trim(),
    ).toBe(PIPE_TABLE)
  })

  test('converts Prettier-formatted tables written with - cells', () => {
    expect(
      markdocToMarkdown(
        '{% table %}\n\n- Name\n- Value\n\n---\n\n- `a`\n- 1\n\n{% /table %}',
      ).trim(),
    ).toBe(PIPE_TABLE)
  })
})

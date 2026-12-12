import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { ProjectEmailTemplateId } from '@appwrite.io/console'
import { EMAIL_TEMPLATE_TYPES } from '@/lib/email-templates'

/**
 * Every template id the server accepts is listed in
 * `app/config/locale/templates.php`, and both project template endpoints derive
 * their whitelist from it. The Console's catalog is what users can actually
 * edit, so a template missing here is a template nobody can brand or localize.
 */
function serverTemplateIds(): string[] {
  const config = readFileSync(
    new URL('../../../../app/config/locale/templates.php', import.meta.url),
    'utf8',
  )
  const start = config.indexOf("'email' => [")
  const block = config.slice(start, config.indexOf(']', start))

  // Quoted values sit on the odd positions; the first one is the `email` key.
  return block
    .split("'")
    .filter((_, index) => index % 2 === 1)
    .slice(1)
}

function sorted(ids: string[]): string[] {
  return [...ids].sort()
}

describe('email template catalog', () => {
  test('covers every template id the server supports', () => {
    const catalog = EMAIL_TEMPLATE_TYPES.map(({ type }) => type as string)

    expect(sorted(catalog)).toEqual(sorted(serverTemplateIds()))
  })

  test('covers every template id the SDK enum exposes', () => {
    const catalog = EMAIL_TEMPLATE_TYPES.map(({ type }) => type as string)

    expect(sorted(catalog)).toEqual(
      sorted(Object.values(ProjectEmailTemplateId)),
    )
  })

  test('documents the variables of both OTP verification templates', () => {
    for (const type of [
      ProjectEmailTemplateId.OtpVerification,
      ProjectEmailTemplateId.OtpRecovery,
    ]) {
      const entry = EMAIL_TEMPLATE_TYPES.find((it) => it.type === type)

      expect(entry).toBeDefined()
      expect(entry?.variables.map((it) => it.variable)).toEqual([
        '{{user}}',
        '{{project}}',
        '{{otp}}',
        '{{agentClient}}',
        '{{agentDevice}}',
        '{{agentOs}}',
        '{{phrase}}',
      ])
    }
  })

  test('labels every template distinctly', () => {
    const labels = EMAIL_TEMPLATE_TYPES.map(({ label }) => label)

    expect(new Set(labels).size).toBe(labels.length)
  })
})

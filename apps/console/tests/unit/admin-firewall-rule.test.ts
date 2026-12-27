import { describe, expect, test } from 'bun:test'
import { WafRuleAction } from '@appwrite.io/console'
import {
  rulePresetFromSearch,
  ruleLinkSearch,
  signUpRulePreset,
} from '@/lib/admin/firewall-rule'
import {
  adminSearchSchema,
  adminShareUrl,
  withoutAction,
} from '@/lib/admin/search'
import { fitsConditionsBuilder } from '@/lib/firewall/conditions'
import { consoleRuleReach } from '@/lib/firewall/reach'
import { parseSearch } from '@/lib/router-search'

/** What an Admin page reads from a link's query string. */
const open = (query: string) => adminSearchSchema.parse(parseSearch(query))
const preset = (query: string) => rulePresetFromSearch(open(query))

const IP = '{"method":"equal","attribute":"ip","values":["203.0.113.7"]}'

describe('firewall rule links', () => {
  test('a link written by hand fills in the form', () => {
    expect(
      preset(
        `?action=rule&rule=rateLimit&name=Slow+sign-ins&description=Password+guessing&priority=20&conditions=[${IP}]&config={"limit":10,"interval":60}`,
      ),
    ).toEqual({
      action: WafRuleAction.RateLimit,
      name: 'Slow sign-ins',
      description: 'Password guessing',
      priority: 20,
      conditions: [
        { method: 'equal', attribute: 'ip', values: ['203.0.113.7'] },
      ],
      rateLimit: {
        limit: 10,
        interval: 60,
        key: undefined,
        strategy: undefined,
        maxBucketSize: undefined,
      },
    })
  })

  test('a copied link opens the same rule', () => {
    const rule = signUpRulePreset('203.0.113.7')
    const url = new URL(
      adminShareUrl('/admin/firewall', ruleLinkSearch(rule)),
      'https://appwrite.test',
    )
    expect(url.pathname).toBe('/admin/firewall')
    expect(preset(url.search)).toMatchObject(rule)
  })

  test('the rule for a session address stops new sign-ups only', () => {
    const { conditions = [] } = signUpRulePreset('203.0.113.7')
    const reach = consoleRuleReach('deny', conditions)
    expect(fitsConditionsBuilder(conditions)).toBe(true)
    expect(reach.broad).toBe(false)
    expect(reach.notes.join(' ')).not.toContain('already have an account')
  })

  test.each(['bypass', 'redirect', 'challenge', 'nonsense'])(
    'a link cannot pick %s',
    (action) => {
      expect(
        preset(`?action=rule&rule=${action}&conditions=[${IP}]`).action,
      ).toBeUndefined()
    },
  )

  test('one unreadable condition drops them all, so the rule never gets wider', () => {
    for (const bad of [
      '{"method":"equal"}',
      '{"method":"or","values":[]}',
      '{"method":"equal","attribute":"ip","values":[{"a":1}]}',
      '7',
    ]) {
      expect(
        preset(`?action=rule&conditions=[${IP},${bad}]`).conditions,
      ).toBeUndefined()
    }
    expect(preset('?action=rule&conditions=ip').conditions).toBeUndefined()
  })

  test('limits out of range stay at their default', () => {
    const { priority, rateLimit } = preset(
      '?action=rule&rule=rateLimit&priority=1.5&config={"limit":0,"interval":99999999,"key":"email"}',
    )
    expect(priority).toBeUndefined()
    expect(Object.values(rateLimit ?? {}).every((v) => v === undefined)).toBe(
      true,
    )
  })

  test('closing the form clears every rule field from the URL', () => {
    const search = open(
      `?q=relay&action=rule&rule=deny&name=x&description=y&priority=5&conditions=[${IP}]&config={}`,
    )
    expect(withoutAction(search)).toEqual({ q: 'relay' })
  })
})

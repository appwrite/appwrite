import { describe, expect, test } from 'bun:test'
import { consoleRuleReach } from '@/lib/firewall/reach'

const equal = (attribute: string, ...values: string[]) => ({
  method: 'equal',
  attribute,
  values,
})
const SIGN_UPS = [equal('method', 'POST'), equal('path', '/v1/account')]

const isBroad = (conditions: unknown[], action = 'deny') =>
  consoleRuleReach(action, conditions).broad

describe('consoleRuleReach', () => {
  test('one address is not broad, on one path or the whole Console', () => {
    expect(isBroad([equal('ip', '203.0.113.7'), ...SIGN_UPS])).toBe(false)
    expect(isBroad([equal('ip', '203.0.113.7')])).toBe(false)
    expect(isBroad([equal('ip', '2001:db8:1:2::/64')])).toBe(false)
  })

  test('an address on the whole Console says existing accounts stop too', () => {
    const whole = consoleRuleReach('deny', [equal('ip', '203.0.113.7')]).notes
    const signUps = consoleRuleReach('deny', [
      equal('ip', '203.0.113.7'),
      ...SIGN_UPS,
    ]).notes
    expect(whole.join(' ')).toContain('people who already have an account')
    expect(signUps.join(' ')).not.toContain(
      'people who already have an account',
    )
    expect(signUps.join(' ')).toContain('The rest of the Console keeps working')
  })

  test('/v1 is the whole API, not one path', () => {
    const { notes } = consoleRuleReach('deny', [
      equal('ip', '203.0.113.7'),
      { method: 'startsWith', attribute: 'path', values: ['/v1/'] },
    ])
    expect(notes.join(' ')).toContain('people who already have an account')
  })

  test.each([
    ['no conditions', []],
    ['only a path', SIGN_UPS],
    ['a country', [equal('country', 'IN'), ...SIGN_UPS]],
    ['a wide IPv4 range', [equal('ip', '203.0.0.0/16'), ...SIGN_UPS]],
    ['a wide IPv6 range', [equal('ip', '2001:db8::/32'), ...SIGN_UPS]],
    [
      'everyone but one address',
      [{ method: 'notEqual', attribute: 'ip', values: ['203.0.113.7'] }],
    ],
    [
      'a missing header',
      [{ method: 'isNull', attribute: 'headers.origin', values: [] }],
    ],
    ['a network', [equal('autonomousSystemNumber', '14061'), ...SIGN_UPS]],
    [
      'part of a user agent',
      [
        { method: 'contains', attribute: 'userAgent', values: ['curl/'] },
        ...SIGN_UPS,
      ],
    ],
    ['an unreadable condition', ['not json']],
  ])('%s is broad', (_name, conditions) => {
    expect(isBroad(conditions)).toBe(true)
  })

  test('a user agent current browsers send is broad, a made-up one is not', () => {
    const agent = (chrome: string) =>
      equal(
        'userAgent',
        `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${chrome} Safari/537.36`,
      )
    expect(isBroad([agent('143.0.0.0'), ...SIGN_UPS])).toBe(true)
    expect(isBroad([agent('147.0.7617.90'), ...SIGN_UPS])).toBe(false)
  })

  test('several values match any of them, so the widest decides', () => {
    expect(isBroad([equal('ip', '203.0.113.7', '198.51.100.4')])).toBe(false)
    expect(isBroad([equal('ip', '203.0.113.7', '10.0.0.0/8')])).toBe(true)
  })

  test('an or group is as wide as its widest branch, an and group as its narrowest', () => {
    const branches = [equal('ip', '203.0.113.7'), equal('path', '/v1/account')]
    expect(isBroad([{ method: 'or', values: branches }])).toBe(true)
    expect(isBroad([{ method: 'and', values: branches }])).toBe(false)
  })

  test('reads conditions as the API stores them, objects or JSON', () => {
    expect(isBroad([JSON.stringify(equal('ip', '203.0.113.7'))])).toBe(false)
  })

  test('a rate limit is broad on the whole API, not on one path', () => {
    expect(isBroad([], 'rateLimit')).toBe(true)
    expect(isBroad(SIGN_UPS, 'rateLimit')).toBe(false)
    expect(isBroad([equal('ip', '203.0.113.7')], 'rateLimit')).toBe(false)
  })

  test('a challenge says it blocks like a deny; a bypass stops nobody', () => {
    const conditions = [equal('ip', '203.0.113.7')]
    expect(consoleRuleReach('challenge', conditions).notes.join(' ')).toContain(
      'blocks like Deny',
    )
    expect(consoleRuleReach('bypass', [])).toEqual({ broad: false, notes: [] })
  })
})

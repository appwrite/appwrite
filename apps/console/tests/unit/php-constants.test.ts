import { describe, expect, test } from 'bun:test'
import { PhpConstants, phpArray } from '../../scripts/lib/php-constants'

const GENERATOR = 'Acme\\Compose\\Generator'

const SOURCES: Record<string, string> = {
  [GENERATOR]: [
    '<?php',
    '',
    'namespace Acme\\Compose;',
    '',
    'use Acme\\Network\\Https;',
    'use Acme\\Network\\{Ports, Schemes as Scheme};',
    '',
    '/**',
    " * Mentions 'quotes' and const NOT_PARSED = 'comment';",
    ' */',
    'class Generator extends Base implements Contract',
    '{',
    "    // const IGNORED = 'comment';",
    "    public const string ROUTER = 'redirect';",
    '',
    "    private const string PREFIX = 'traefik.http.routers.' . self::ROUTER;",
    '',
    '    #[Deprecated]',
    '    private const array LABELS = [',
    "        self::PREFIX . '.rule' => '!Host(`' . Https::LOCALHOST . '`) && Host(`${_APP_DOMAIN}`)',",
    "        self::PREFIX . '.port' => Ports::HTTPS,",
    "        self::PREFIX . '.scheme' => Scheme::SECURE,",
    "        'class' => Https::class,",
    "        'escaped' => 'it\\'s a \\\\ path \\n',",
    '    ];',
    '',
    "    const LIST = ['a', 5 => 'b', 'c', '9' => 'd', 'e'], FLAG = true;",
    '',
    '    public function render(string $name): string',
    '    {',
    '        $template = <<<YAML',
    "        name: {$name} 'unbalanced",
    '        YAML;',
    '',
    '        return "{$template} \\"$name\\" const FAKE = \'x\';" . self::ROUTER;',
    '    }',
    '}',
  ].join('\n'),
  'Acme\\Compose\\Base': [
    '<?php',
    'namespace Acme\\Compose;',
    'abstract class Base',
    '{',
    "    public const string INHERITED = 'from ' . self::NAME;",
    "    private const string NAME = 'base';",
    '}',
  ].join('\n'),
  'Acme\\Compose\\Contract': [
    '<?php',
    'namespace Acme\\Compose;',
    'interface Contract',
    '{',
    "    public const string DECLARED = 'contract';",
    '}',
  ].join('\n'),
  'Acme\\Network\\Https': [
    '<?php',
    'namespace Acme\\Network;',
    'class Https',
    '{',
    "    public const string LOCALHOST = 'localhost';",
    '}',
  ].join('\n'),
  'Acme\\Network\\Ports': [
    '<?php',
    'namespace Acme\\Network;',
    'class Ports',
    '{',
    '    public const int HTTPS = 443;',
    '}',
  ].join('\n'),
  'Acme\\Network\\Schemes': [
    '<?php',
    'namespace Acme\\Network;',
    'class Schemes',
    '{',
    "    public const string SECURE = 'https';",
    '}',
  ].join('\n'),
  Broken: [
    '<?php',
    'class Broken',
    '{',
    "    const CALL = \\strtoupper('x');",
    '    const TEMPLATE = "a $b";',
    '    const SUM = 1 + 2;',
    '    const LOOP = self::LOOP;',
    '    const MISSING = self::NOWHERE;',
    "    const JOINED = 'a' . ['b'];",
    '}',
  ].join('\n'),
  Mismatched: ['<?php', 'class Other', '{', '}'].join('\n'),
}

function constants(): PhpConstants {
  return new PhpConstants((name) => {
    const source = SOURCES[name]
    if (source === undefined) throw new Error(`No source for ${name}`)
    return source
  })
}

describe('php constants', () => {
  test('evaluates concatenated class constants across imports', () => {
    const labels = phpArray(constants().get(GENERATOR, 'LABELS'), 'LABELS')

    expect([...labels]).toEqual([
      [
        'traefik.http.routers.redirect.rule',
        '!Host(`localhost`) && Host(`${_APP_DOMAIN}`)',
      ],
      ['traefik.http.routers.redirect.port', 443],
      ['traefik.http.routers.redirect.scheme', 'https'],
      ['class', 'Acme\\Network\\Https'],
      ['escaped', "it's a \\ path \\n"],
    ])
  })

  test('assigns php array keys', () => {
    const list = phpArray(constants().get(GENERATOR, 'LIST'), 'LIST')

    expect([...list]).toEqual([
      [0, 'a'],
      [5, 'b'],
      [6, 'c'],
      [9, 'd'],
      [10, 'e'],
    ])
    expect(constants().get(GENERATOR, 'FLAG')).toBe(true)
  })

  test('resolves inherited constants in their declaring class', () => {
    expect(constants().get(GENERATOR, 'INHERITED')).toBe('from base')
    expect(constants().get(GENERATOR, 'DECLARED')).toBe('contract')
  })

  test('reports whether a class or its parents declare a constant', () => {
    expect(constants().has(GENERATOR, 'LABELS')).toBe(true)
    expect(constants().has(GENERATOR, 'INHERITED')).toBe(true)
    expect(constants().has(GENERATOR, 'DECLARED')).toBe(true)
    for (const name of ['ABSENT', 'NOT_PARSED', 'IGNORED', 'FAKE']) {
      expect(constants().has(GENERATOR, name)).toBe(false)
    }
    expect(constants().has('Broken', 'SUM')).toBe(true)
    expect(() => constants().has('Mismatched', 'ANY')).toThrow(
      'the source declares Other',
    )
  })

  test('ignores constants named in comments, strings and heredocs', () => {
    for (const name of ['NOT_PARSED', 'IGNORED', 'FAKE']) {
      expect(() => constants().get(GENERATOR, name)).toThrow('is not defined')
    }
  })

  test('refuses expressions it cannot evaluate exactly', () => {
    for (const name of ['CALL', 'TEMPLATE', 'SUM']) {
      expect(() => constants().get('Broken', name)).toThrow('unsupported PHP')
    }
    expect(() => constants().get('Broken', 'LOOP')).toThrow('refers to itself')
    expect(() => constants().get('Broken', 'MISSING')).toThrow(
      'Broken::NOWHERE is not defined',
    )
    expect(() => constants().get('Broken', 'JOINED')).toThrow(
      'concatenates an array',
    )
  })

  test('refuses a source that declares another class', () => {
    expect(() => constants().get('Mismatched', 'ANY')).toThrow(
      'the source declares Other',
    )
  })
})

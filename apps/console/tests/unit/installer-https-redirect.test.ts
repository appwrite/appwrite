import { describe, expect, test } from 'bun:test'
import {
  INSTALLER_GENERATOR,
  installerHttpsRedirect,
} from '../../scripts/lib/installer-https-redirect'
import { PhpConstants } from '../../scripts/lib/php-constants'

const HTTPS = 'Appwrite\\Network\\Https'

function installer(constants: string[]): PhpConstants {
  const sources: Record<string, string> = {
    [INSTALLER_GENERATOR]: [
      '<?php',
      'namespace Appwrite\\Docker\\Compose;',
      'use Appwrite\\Network\\Https;',
      'class Generator',
      '{',
      "    public const string ROUTER_HTTPS_REDIRECT = 'appwrite_https_redirect';",
      ...constants,
      '    public function generate(): string',
      '    {',
      "        return '';",
      '    }',
      '}',
    ].join('\n'),
    [HTTPS]: [
      '<?php',
      'namespace Appwrite\\Network;',
      'class Https',
      '{',
      "    public const string LOCALHOST = 'localhost';",
      '}',
    ].join('\n'),
  }
  return new PhpConstants((name) => {
    const source = sources[name]
    if (source === undefined) throw new Error(`No source for ${name}`)
    return source
  })
}

const SERVICE = "    public const string HTTPS_REDIRECT_SERVICE = 'appwrite';"

const ROUTER =
  "    public const string HTTPS_REDIRECT_ROUTER = 'traefik.http.routers.' . self::ROUTER_HTTPS_REDIRECT;"

const LABELS = [
  '    private const array HTTPS_REDIRECT_LABELS = [',
  "        self::HTTPS_REDIRECT_ROUTER . '.rule' => '!Host(`' . Https::LOCALHOST . '`)',",
  "        self::HTTPS_REDIRECT_ROUTER . '.priority' => '2000',",
  '    ];',
]

describe('installer https redirect', () => {
  test('renders the labels of an installer that declares the redirect', () => {
    expect(
      installerHttpsRedirect(installer([SERVICE, ROUTER, ...LABELS])),
    ).toEqual({
      service: 'appwrite',
      labels: [
        'traefik.http.routers.appwrite_https_redirect.rule=!Host(`localhost`)',
        'traefik.http.routers.appwrite_https_redirect.priority=2000',
      ],
    })
  })

  test('renders no labels for an installer without the redirect', () => {
    expect(installerHttpsRedirect(installer([]))).toEqual({
      service: null,
      labels: [],
    })
    expect(installerHttpsRedirect(installer([SERVICE, ROUTER]))).toEqual({
      service: null,
      labels: [],
    })
  })

  test('keeps an empty label list the installer declares', () => {
    expect(
      installerHttpsRedirect(
        installer([
          SERVICE,
          '    private const array HTTPS_REDIRECT_LABELS = [];',
        ]),
      ),
    ).toEqual({ service: 'appwrite', labels: [] })
  })

  test('refuses labels without the service they belong to', () => {
    expect(() =>
      installerHttpsRedirect(installer([ROUTER, ...LABELS])),
    ).toThrow(`${INSTALLER_GENERATOR}::HTTPS_REDIRECT_SERVICE is not defined`)
  })

  test('refuses declared labels it cannot evaluate exactly', () => {
    expect(() =>
      installerHttpsRedirect(
        installer([
          SERVICE,
          "    private const array HTTPS_REDIRECT_LABELS = [\\strtoupper('a') => 'b'];",
        ]),
      ),
    ).toThrow('unsupported PHP')
    expect(() =>
      installerHttpsRedirect(
        installer([SERVICE, '    private const HTTPS_REDIRECT_LABELS = null;']),
      ),
    ).toThrow(`${INSTALLER_GENERATOR}::HTTPS_REDIRECT_LABELS is not an array`)
    expect(() =>
      installerHttpsRedirect(
        installer([
          SERVICE,
          "    private const array HTTPS_REDIRECT_LABELS = ['a' => 1];",
        ]),
      ),
    ).toThrow(`${INSTALLER_GENERATOR}::HTTPS_REDIRECT_LABELS is not a string`)
  })
})

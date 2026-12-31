import { describe, expect, test } from 'bun:test'
import {
  DRM_FAILURE_COPY,
  describeDashFailure,
  describeShakaErrorDetail,
  drmCodecMime,
  fairPlayPlayerConfig,
  playsOnlyFairPlay,
  probeDrmSupport,
  probeKeySystemScheme,
  protectedOutputDecryptable,
  resolveProtectedPlayback,
  servedCodec,
  type DrmSupport,
} from '@/lib/videos/drm-playback'
import {
  describeVideoDrmError,
  VIDEO_DRM_ERROR_DESCRIPTIONS,
} from '@/lib/videos/drm-errors'

/**
 * A browser that answers `requestMediaKeySystemAccess` from a table: the key
 * systems it has, and per system the schemes it echoes back (`null` drops the
 * field, as an older browser does).
 */
function fakeBrowser(
  systems: Record<string, Record<string, boolean | null>>,
  vendor = 'Google Inc.',
) {
  return {
    vendor,
    requestMediaKeySystemAccess: async (
      keySystem: string,
      configs: MediaKeySystemConfiguration[],
    ) => {
      const schemes = systems[keySystem]
      const requested = (
        configs[0].videoCapabilities?.[0] as { encryptionScheme?: string }
      ).encryptionScheme as string
      if (!schemes || schemes[requested] === false || !(requested in schemes)) {
        throw new Error('NotSupportedError')
      }
      const echoed = schemes[requested] === null ? undefined : requested
      return {
        getConfiguration: () => ({
          videoCapabilities: [{ contentType: '', encryptionScheme: echoed }],
        }),
      } as unknown as MediaKeySystemAccess
    },
  }
}

const support = (
  systems: DrmSupport['systems'],
  patch: Partial<DrmSupport> = {},
): DrmSupport => ({
  secure: true,
  eme: true,
  allowed: true,
  mse: true,
  systems,
  ...patch,
})

/** Safari: FairPlay for cbcs, nothing else. */
const safari = (patch: Partial<DrmSupport> = {}) =>
  support({ fairplay: { cenc: false, cbcs: true } }, patch)

const ready = (cmaf: number, dash: number) => ({
  cmaf: Array.from({ length: cmaf }, (_, i) => `cmaf${i}`),
  dash: Array.from({ length: dash }, (_, i) => `dash${i}`),
})

describe('probing the browser', () => {
  test('reads a scheme as supported only when the browser echoes it', async () => {
    const chrome = fakeBrowser({
      'com.widevine.alpha': { cenc: true, cbcs: true },
    })
    expect(
      await probeKeySystemScheme(
        chrome,
        'com.widevine.alpha',
        'cbcs',
        drmCodecMime('h264'),
      ),
    ).toBe(true)
  })

  test('reads a dropped encryptionScheme as unknown', async () => {
    const older = fakeBrowser({
      'com.widevine.alpha': { cenc: null, cbcs: null },
    })
    expect(
      await probeKeySystemScheme(
        older,
        'com.widevine.alpha',
        'cenc',
        drmCodecMime('vp9'),
      ),
    ).toBeNull()
  })

  test('reads a refused system as unsupported', async () => {
    expect(
      await probeKeySystemScheme(
        fakeBrowser({}),
        'com.widevine.alpha',
        'cenc',
        drmCodecMime(null),
      ),
    ).toBe(false)
  })

  test('reports no EME outside a secure context, without asking the browser', async () => {
    const result = await probeDrmSupport('h264', {
      nav: fakeBrowser({ 'org.w3.clearkey': { cenc: true, cbcs: true } }),
      secure: false,
      allowed: true,
      mse: true,
    })
    expect(result).toEqual({
      secure: false,
      eme: true,
      allowed: true,
      mse: true,
      systems: {},
    })
  })

  test('reports whether Media Source Extensions exist', async () => {
    const result = await probeDrmSupport('h264', {
      nav: fakeBrowser({}),
      secure: true,
      allowed: true,
      mse: false,
    })
    expect(result.mse).toBe(false)
  })

  test('never offers Clear Key on WebKit, which grants it but cannot play it', async () => {
    const safari = fakeBrowser(
      {
        'org.w3.clearkey': { cenc: true, cbcs: true },
        'com.apple.fps': { cbcs: true },
      },
      'Apple Computer, Inc.',
    )
    const result = await probeDrmSupport('h264', {
      nav: safari,
      secure: true,
      allowed: true,
    })
    expect(result.systems.clearkey).toBeUndefined()
    expect(result.systems.fairplay).toEqual({ cenc: false, cbcs: true })
  })

  test('falls back to the legacy PlayReady key system', async () => {
    const edge = fakeBrowser({
      'com.microsoft.playready': { cenc: true, cbcs: false },
    })
    const result = await probeDrmSupport('h264', {
      nav: edge,
      secure: true,
      allowed: true,
    })
    expect(result.systems.playready).toEqual({ cenc: true, cbcs: false })
  })

  test('probes the codec the manifest serves first', () => {
    expect(
      servedCodec([
        { codec: 'vp9', status: 'ready' },
        { codec: 'h264', status: 'ready' },
      ]),
    ).toBe('h264')
    expect(servedCodec([{ codec: 'vp9', status: 'ready' }])).toBe('vp9')
    expect(drmCodecMime('vp9')).toContain('vp09')
  })
})

describe('choosing the output of a protected video', () => {
  test('prefers CMAF when the browser decrypts cbcs', () => {
    expect(
      resolveProtectedPlayback(
        ready(1, 1),
        support({ widevine: { cenc: true, cbcs: true } }),
      ),
    ).toEqual({ kind: 'play', output: 'cmaf', manifest: 'dash' })
  })

  test('falls back to DASH for a browser that decrypts only cenc', () => {
    expect(
      resolveProtectedPlayback(
        ready(1, 1),
        support({ playready: { cenc: true, cbcs: false } }),
      ),
    ).toEqual({ kind: 'play', output: 'dash', manifest: 'dash' })
  })

  test('keeps a saved format the browser decrypts, and ignores one it cannot', () => {
    const both = support({ widevine: { cenc: true, cbcs: true } })
    expect(resolveProtectedPlayback(ready(1, 1), both, 'dash')).toEqual({
      kind: 'play',
      output: 'dash',
      manifest: 'dash',
    })
    const cencOnly = support({ widevine: { cenc: true, cbcs: false } })
    expect(resolveProtectedPlayback(ready(1, 1), cencOnly, 'cmaf')).toEqual({
      kind: 'play',
      output: 'dash',
      manifest: 'dash',
    })
  })

  test('tries an output the browser did not answer for', () => {
    expect(
      resolveProtectedPlayback(
        ready(1, 0),
        support({ widevine: { cenc: null, cbcs: null } }),
      ),
    ).toEqual({ kind: 'play', output: 'cmaf', manifest: 'dash' })
  })

  test('blocks an insecure page first', () => {
    expect(
      resolveProtectedPlayback(
        ready(1, 1),
        support({ widevine: { cenc: true, cbcs: true } }, { secure: false }),
      ),
    ).toEqual({ kind: 'blocked', reason: 'insecure' })
  })

  test("plays CMAF with FairPlay, through CMAF's HLS playlist, in a browser that only has FairPlay", () => {
    expect(resolveProtectedPlayback(ready(1, 1), safari())).toEqual({
      kind: 'play',
      output: 'cmaf',
      manifest: 'hls',
    })
  })

  test('never plays DASH with FairPlay, even when DASH was the saved choice', () => {
    expect(resolveProtectedPlayback(ready(1, 1), safari(), 'dash')).toEqual({
      kind: 'play',
      output: 'cmaf',
      manifest: 'hls',
    })
  })

  test('asks for a CMAF rendition when FairPlay is the only system and only DASH is ready', () => {
    expect(resolveProtectedPlayback(ready(0, 2), safari())).toEqual({
      kind: 'blocked',
      reason: 'fairplay-needs-cmaf',
    })
  })

  test('plays FairPlay only with Media Source Extensions, which fetch the stream with the viewer access', () => {
    expect(
      resolveProtectedPlayback(ready(1, 1), safari({ mse: false })),
    ).toEqual({ kind: 'blocked', reason: 'unsupported' })
  })

  test('keeps the DASH manifests first in a browser that also has FairPlay', () => {
    expect(
      resolveProtectedPlayback(
        ready(1, 1),
        support({
          widevine: { cenc: true, cbcs: true },
          fairplay: { cenc: false, cbcs: true },
        }),
      ),
    ).toEqual({ kind: 'play', output: 'cmaf', manifest: 'dash' })
  })

  test('never resolves to the hls output, and plays the HLS playlist only for CMAF', () => {
    const supports = [
      safari(),
      safari({ mse: false }),
      support({ widevine: { cenc: true, cbcs: true } }),
      support({ widevine: { cenc: null, cbcs: null } }),
      support({ playready: { cenc: true, cbcs: false } }),
      support({}),
    ]
    const readies = [ready(1, 1), ready(1, 0), ready(0, 1), ready(0, 0)]
    for (const browser of supports) {
      for (const outputs of readies) {
        for (const saved of [null, 'hls', 'cmaf', 'dash', 'source']) {
          const result = resolveProtectedPlayback(outputs, browser, saved)
          if (result.kind !== 'play') continue
          expect(['cmaf', 'dash']).toContain(result.output)
          if (result.manifest === 'hls') expect(result.output).toBe('cmaf')
        }
      }
    }
  })

  test('offers CMAF and not DASH in the format menu of a FairPlay browser', () => {
    expect(protectedOutputDecryptable(safari(), 'cmaf')).toBe(true)
    expect(protectedOutputDecryptable(safari(), 'dash')).toBe(false)
    expect(playsOnlyFairPlay(safari())).toBe(true)
    expect(protectedOutputDecryptable(safari({ mse: false }), 'cmaf')).toBe(
      false,
    )
    expect(
      playsOnlyFairPlay(support({ widevine: { cenc: true, cbcs: true } })),
    ).toBe(false)
    expect(playsOnlyFairPlay(null)).toBe(false)
  })

  test('says when the browser decrypts neither output', () => {
    expect(resolveProtectedPlayback(ready(1, 1), support({}))).toEqual({
      kind: 'blocked',
      reason: 'unsupported',
    })
    expect(
      resolveProtectedPlayback(ready(1, 1), support({}, { allowed: false })),
    ).toEqual({ kind: 'blocked', reason: 'embed-policy' })
  })
})

describe('configuring Shaka for FairPlay', () => {
  const config = fairPlayPlayerConfig({
    licenseUrl:
      'http://localhost/v1/videos/v/outputs/cmaf/licenses/fairplay?project=p',
    certificateUrl:
      'http://localhost/v1/videos/v/outputs/cmaf/licenses/fairplay/certificate?project=p',
  })

  test('licenses FairPlay alone, so the playlist keys of other systems stay unused', () => {
    expect(Object.keys(config.drm.servers)).toEqual(['com.apple.fps'])
    expect(config.drm.servers['com.apple.fps']).toContain(
      '/outputs/cmaf/licenses/fairplay?',
    )
    expect(config.drm.preferredKeySystems).toEqual(['com.apple.fps'])
  })

  test('fetches the certificate from the CMAF certificate route', () => {
    expect(config.drm.advanced['com.apple.fps'].serverCertificateUri).toContain(
      '/outputs/cmaf/licenses/fairplay/certificate?',
    )
  })

  test("streams through Media Source Extensions, not Safari's own HLS", () => {
    expect(config.streaming.useNativeHlsForFairPlay).toBe(false)
  })
})

/** A Shaka license failure: 6007 wrapping the HTTP error the license route answered. */
function licenseFailure(status: number, body: unknown) {
  return {
    code: 6007,
    category: 6,
    data: [
      {
        code: 1001,
        category: 1,
        data: [
          'http://localhost/v1/videos/v/outputs/cmaf/licenses/widevine?project=p',
          status,
          JSON.stringify(body),
          {},
          2,
        ],
      },
      { sessionId: 's' },
    ],
  }
}

/** A Shaka FairPlay certificate failure: 6017 wrapping the HTTP error of the certificate route. */
function certificateFailure(status: number, body: unknown) {
  return {
    code: 6017,
    category: 6,
    data: [
      {
        code: 1001,
        category: 1,
        data: [
          'http://localhost/v1/videos/v/outputs/cmaf/licenses/fairplay/certificate?project=p',
          status,
          JSON.stringify(body),
          {},
          5,
        ],
      },
    ],
  }
}

describe('describing a protected playback failure', () => {
  test('blames the provider when it refused the license', () => {
    const failure = describeDashFailure(
      licenseFailure(424, { type: 'video_license_failed', code: 424 }),
      'console',
    )
    expect(failure).toMatchObject({
      status: 424,
      type: 'video_license_failed',
      action: 'providers',
      refusal: false,
    })
    expect(failure?.message).toBe(
      VIDEO_DRM_ERROR_DESCRIPTIONS.video_license_failed.message,
    )
  })

  test('asks for a provider when the manifest names no system', () => {
    const manifest = {
      code: 1001,
      data: [
        'http://localhost/v1/videos/v/outputs/cmaf/master.mpd',
        409,
        JSON.stringify({ type: 'video_protection_unavailable' }),
        {},
        0,
      ],
    }
    expect(describeDashFailure(manifest, 'console')).toMatchObject({
      type: 'video_protection_unavailable',
      action: 'providers',
    })
  })

  test('reads a missing key as not ready, never as a refusal', () => {
    expect(
      describeDashFailure(
        licenseFailure(404, { type: 'video_key_not_found' }),
        'console',
      ),
    ).toMatchObject({ refusal: false, action: 'renditions' })
  })

  test('keeps a permission refusal for the refusal screens', () => {
    expect(
      describeDashFailure(
        licenseFailure(401, { type: 'user_unauthorized' }),
        'end-user',
      ),
    ).toMatchObject({ refusal: true, status: 401 })
  })

  test('asks to wait after too many license requests', () => {
    expect(
      describeDashFailure(
        licenseFailure(429, { type: 'general_rate_limit_exceeded' }),
        'console',
      )?.message,
    ).toContain('Wait a minute')
  })

  test('gives a viewer who is not a member no provider details', () => {
    const failure = describeDashFailure(
      licenseFailure(424, { type: 'video_license_failed' }),
      'end-user',
    )
    expect(failure).toMatchObject({
      message: DRM_FAILURE_COPY.failed,
      action: null,
    })
  })

  test('reads an unreachable license server', () => {
    expect(
      describeDashFailure(
        { code: 6007, data: [{ code: 1002, data: [] }] },
        'console',
      )?.message,
    ).toBe(DRM_FAILURE_COPY.unreachable)
  })

  test('reads a refused FairPlay certificate as the license route refusal it is', () => {
    const failure = describeDashFailure(
      certificateFailure(409, { type: 'video_protection_unavailable' }),
      'console',
      { fairPlay: true },
    )
    expect(failure).toMatchObject({
      status: 409,
      type: 'video_protection_unavailable',
      action: 'providers',
      refusal: false,
    })
    expect(
      describeDashFailure(
        certificateFailure(409, { type: 'video_protection_unavailable' }),
        'end-user',
        { fairPlay: true },
      ),
    ).toMatchObject({ message: DRM_FAILURE_COPY.failed, action: null })
    expect(
      describeDashFailure(
        { code: 6017, data: [{ code: 1002, data: [] }] },
        'console',
        { fairPlay: true },
      )?.message,
    ).toBe(DRM_FAILURE_COPY.unreachable)
  })

  test('blames the FairPlay certificate when the browser refuses it', () => {
    expect(
      describeDashFailure({ code: 6004, data: [] }, 'console', {
        fairPlay: true,
      }),
    ).toMatchObject({
      message: DRM_FAILURE_COPY.certificate,
      action: 'providers',
    })
    expect(
      describeDashFailure({ code: 6006, data: [] }, 'console', {
        fairPlay: true,
      })?.message,
    ).toBe(DRM_FAILURE_COPY.certificate)
    expect(
      describeDashFailure({ code: 6004, data: [] }, 'end-user', {
        fairPlay: true,
      })?.action,
    ).toBeNull()
  })

  test('blames the FairPlay certificate when the browser cannot use the FairPlay license', () => {
    expect(
      describeDashFailure({ code: 6008, data: [] }, 'console', {
        fairPlay: true,
      }),
    ).toMatchObject({
      message: DRM_FAILURE_COPY.fairPlayLicense,
      action: 'providers',
    })
  })

  test.each([
    [6001, DRM_FAILURE_COPY.noSystem],
    [6012, DRM_FAILURE_COPY.noSystem],
    [6002, DRM_FAILURE_COPY.cdm],
    [6006, DRM_FAILURE_COPY.cdm],
    [6008, DRM_FAILURE_COPY.rejected],
    [6015, DRM_FAILURE_COPY.certificate],
    [6014, DRM_FAILURE_COPY.expired],
    [4012, DRM_FAILURE_COPY.restricted],
    [6020, DRM_FAILURE_COPY.insecure],
  ])('explains Shaka error %i', (code, message) => {
    expect(describeDashFailure({ code, data: [] }, 'console')?.message).toBe(
      message,
    )
  })

  test('leaves failures DRM does not explain to the player', () => {
    expect(describeDashFailure({ code: 3016, data: [] }, 'console')).toBeNull()
    expect(
      describeDashFailure(
        {
          code: 1001,
          data: ['http://localhost/segment.m4s', 500, 'oops', {}, 1],
        },
        'console',
      ),
    ).toBeNull()
  })

  test('logs a license failure with its status and type', () => {
    expect(
      describeShakaErrorDetail(
        licenseFailure(424, { type: 'video_license_failed' }),
      ),
    ).toBe(
      '6 / 6007 / HTTP 424 / video_license_failed / http://localhost/v1/videos/v/outputs/cmaf/licenses/widevine?project=p',
    )
    expect(
      describeShakaErrorDetail(
        certificateFailure(409, { type: 'video_protection_unavailable' }),
      ),
    ).toBe(
      '6 / 6017 / HTTP 409 / video_protection_unavailable / http://localhost/v1/videos/v/outputs/cmaf/licenses/fairplay/certificate?project=p',
    )
  })
})

describe('describing a DRM refusal of the API', () => {
  test('maps every DRM error type', () => {
    for (const type of Object.keys(VIDEO_DRM_ERROR_DESCRIPTIONS)) {
      expect(describeVideoDrmError({ type, code: 400 })?.type).toBe(type)
    }
  })

  test('reads the type from a raw response', () => {
    expect(
      describeVideoDrmError({
        response: JSON.stringify({ type: 'video_protection_in_use' }),
      })?.action,
    ).toBe('renditions')
  })

  test('reads not implemented as the Clear Key refusal only for Clear Key', () => {
    const error = { type: 'general_not_implemented', code: 405 }
    expect(describeVideoDrmError(error)).toBeNull()
    expect(describeVideoDrmError(error, { clearKey: true })?.message).toContain(
      'development mode',
    )
  })

  test('leaves other errors alone', () => {
    expect(describeVideoDrmError({ type: 'video_not_found' })).toBeNull()
    expect(describeVideoDrmError(new Error('offline'))).toBeNull()
  })
})

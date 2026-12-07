import { describe, expect, test } from 'bun:test'
import { mediaReleased, releaseMediaAfter } from '@/lib/videos/media-release'

/** Only the element's identity is used. */
const media = () => ({}) as HTMLMediaElement

/** A promise settled by hand, as a player's teardown is by the browser. */
function teardown() {
  let resolve!: () => void
  let reject!: (reason: Error) => void
  const promise = new Promise<void>((done, fail) => {
    resolve = done
    reject = fail
  })
  return { promise, resolve, reject }
}

/** Whether `promise` settles without anything else happening first. */
async function settled(promise: Promise<void>): Promise<boolean> {
  let done = false
  void promise.then(() => {
    done = true
  })
  await new Promise((resolve) => setTimeout(resolve, 0))
  return done
}

describe('media release', () => {
  test('an element no player held is free at once', async () => {
    expect(await settled(mediaReleased(media()))).toBe(true)
  })

  test('the next load waits for the teardown', async () => {
    const element = media()
    const destroy = teardown()
    releaseMediaAfter(element, destroy.promise)

    expect(await settled(mediaReleased(element))).toBe(false)
    destroy.resolve()
    expect(await settled(mediaReleased(element))).toBe(true)
  })

  test('waits for every teardown still running, not only the last', async () => {
    const element = media()
    const first = teardown()
    const second = teardown()
    releaseMediaAfter(element, first.promise)
    releaseMediaAfter(element, second.promise)

    second.resolve()
    expect(await settled(mediaReleased(element))).toBe(false)
    first.resolve()
    expect(await settled(mediaReleased(element))).toBe(true)
  })

  test('a failed teardown still frees the element', async () => {
    const element = media()
    const destroy = teardown()
    releaseMediaAfter(element, destroy.promise)

    destroy.reject(new Error('destroy failed'))
    expect(await settled(mediaReleased(element))).toBe(true)
  })

  test('a teardown holds only its own element', async () => {
    releaseMediaAfter(media(), teardown().promise)
    expect(await settled(mediaReleased(media()))).toBe(true)
  })
})

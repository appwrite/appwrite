/**
 * A `<video>` a player is still letting go of.
 *
 * Shaka tears a player down asynchronously and clears the element's source as
 * its last step. Whatever loads into the element before that has finished
 * (another Shaka player, hls.js, a plain file) has the source it just set
 * removed again, and then waits for media that never arrives, with no error.
 * So a teardown is registered here, and every load waits for it.
 */
const releases = new WeakMap<HTMLMediaElement, Promise<void>>()

/** Resolves once every teardown registered for `media` has finished. */
export function mediaReleased(media: HTMLMediaElement): Promise<void> {
  return releases.get(media) ?? Promise.resolve()
}

/** Makes the next load into `media` wait for `teardown`, however it ends. */
export function releaseMediaAfter(
  media: HTMLMediaElement,
  teardown: Promise<unknown>,
): void {
  const released = Promise.allSettled([mediaReleased(media), teardown]).then(
    () => {},
  )
  releases.set(media, released)
}

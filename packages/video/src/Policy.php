<?php

declare(strict_types=1);

namespace Utopia\Video;

use Utopia\Video\Exception\Input;

/**
 * What a licence allows once it is on the device.
 *
 * Only what every system can enforce is modelled. A provider that cannot
 * express one of these leaves it to its own defaults rather than failing.
 */
final class Policy
{
    /**
     * @param  int  $duration  Seconds a licence stays usable; 0 leaves it to the provider.
     * @param  bool  $persistent  Whether a device may keep the licence for offline use.
     *
     * @throws Input
     */
    public function __construct(
        public readonly int $duration = 0,
        public readonly bool $persistent = false,
    ) {
        if ($duration < 0) {
            throw new Input('A licence duration cannot be negative');
        }
    }
}

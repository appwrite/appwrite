<?php

declare(strict_types=1);

namespace Utopia\Video\Adapter;

/**
 * A packager that can encrypt what it packages.
 *
 * Nothing more than a declaration, and that is the point: a backend that does
 * not make it has never heard of Output::protection(), would ignore it, and
 * would write the package in the clear. The facade therefore refuses a
 * protected output on any packager that does not implement this.
 */
interface Protector extends Packager
{
}

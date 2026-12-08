<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\System;

use Exception;

class System
{
    public const X86 = 'x86';

    public const PPC = 'ppc';

    public const ARM64 = 'arm64';

    public const ARMV7 = 'armv7';

    public const ARMV8 = 'armv8';

    private const RegExX86 = '/(x86*|i386|i686)/';

    private const RegexARM64 = '/(arm64|aarch64)/';

    private const RegexARMV7 = '/(armv7)/';

    private const RegexARMV8 = '/(armv8)/';

    private const RegExPPC = '/(ppc*)/';

    /**
     * A list of Linux Disks that are not considered valid
     * These are usually virtual drives or other non-physical devices such as loopback or ram.
     *
     * This list is ran through a contains, meaning for example if 'loop' was in the list,
     * A 'loop0' interface would be considered invalid and not computed.
     *
     * Documentation:
     * Loop - https://man7.org/linux/man-pages/man4/loop.4.html
     * Ram - https://man7.org/linux/man-pages/man4/ram.4.html
     *
     * @var array<int, string>
     */
    private const INVALID_DISKS = [
        'loop',
        'ram',
    ];

    /**
     * A list of Linux Network Interfaces that are not considered valid
     * These are usually virtual interfaces created by tools such as Docker or VirtualBox
     *
     * This list is ran through a contains, meaning for example if 'vboxnet' was in the list,
     * A 'vboxnet0' interface would be considered invalid and not computed.
     *
     * Documentation:
     * veth - https://man7.org/linux/man-pages/man4/veth.4.html
     * docker - https://docs.docker.com/network/
     * lo - Localhost Loopback device, https://man7.org/linux/man-pages/man4/loop.4.html
     * tun - Linux Layer 3 Interface, https://www.kernel.org/doc/html/v5.8/networking/tuntap.html
     * vboxnet - Virtual Machine Networking Interface, https://www.virtualbox.org/manual/ch06.html
     * bonding_masters - https://www.kernel.org/doc/Documentation/networking/bonding.txt
     */
    private const INVALIDNETINTERFACES = [
        'veth',
        'docker',
        'lo',
        'tun',
        'vboxnet',
        '.',
        'bonding_masters',
    ];

    /**
     * Returns the system's OS.
     */
    public static function getOS(): string
    {
    }

    /**
     * Returns the architecture of the system's processor.
     */
    public static function getArch(): string
    {
    }

    /**
     * Returns the architecture's Enum of the system's processor.
     *
     *
     * @throws Exception
     */
    public static function getArchEnum(): string
    {
    }

    /**
     * Returns the system's hostname.
     */
    public static function getHostname(): string
    {
    }

    /**
     * Gets the system's total amount of CPU cores.
     *
     *
     * @throws Exception
     *
     * @deprecated Use {@see self::getCPU()} instead, which returns a float and
     *             honours cgroup CPU limits inside Docker/Kubernetes containers.
     */
    public static function getCPUCores(): int
    {
    }

    /**
     * Gets the amount of CPU available to the current process as a float.
     *
     * On Linux, this respects cgroup v2 (`/sys/fs/cgroup/cpu.max`) and cgroup v1
     * (`cpu.cfs_quota_us` / `cpu.cfs_period_us`) so it returns the effective limit
     * inside Docker or Kubernetes containers (e.g. `0.5` for a 500m CPU limit).
     * Also honours cpuset pinning (`--cpuset-cpus`); if both a quota and a cpuset
     * are set, the smaller of the two is returned. Falls back to the host's
     * physical core count when no limit is configured.
     *
     *
     * @throws Exception
     */
    public static function getCPU(): float
    {
    }

    /**
     * Get percentage CPU usage (between 0 and 100)
     * Reference for formula: https://stackoverflow.com/a/23376195/17300412
     *
     *
     * @throws Exception
     */
    public static function getCPUUsage(int $duration = 1): float
    {
    }

    /**
     * Returns the total amount of RAM available on the system as Megabytes.
     *
     *
     * @throws Exception
     */
    public static function getMemoryTotal(): int
    {
    }

    /**
     * Returns the effective memory capacity in MiB, rounded down.
     *
     * On Linux, reads cgroup v2 memory.max or cgroup v1 memory.limit_in_bytes
     * at the standard container mount paths. The result is capped at the
     * host's total RAM, including when v1 reports a large unlimited sentinel.
     * Falls back to getMemoryTotal() when no readable, finite limit is set.
     *
     * @throws Exception
     */
    public static function getMemory(): int
    {
    }

    /**
     * Returns the total amount of Free RAM available on the system as Megabytes.
     *
     *
     * @throws Exception
     */
    public static function getMemoryFree(): int
    {
    }

    /**
     * Returns the total amount of Available RAM on the system as Megabytes.
     *
     *
     * @throws Exception
     */
    public static function getMemoryAvailable(): int
    {
    }

    /**
     * Returns the total amount of Disk space on the system as Megabytes.
     *
     *
     * @throws Exception
     */
    public static function getDiskTotal(string $directory = __DIR__): int
    {
    }

    /**
     * Returns the total amount of Disk space free on the system as Megabytes.
     *
     *
     * @throws Exception
     */
    public static function getDiskFree(string $directory = __DIR__): int
    {
    }

    /**
     * Returns an array of all the available storage devices on the system containing
     * the current read and write usage in Megabytes.
     * There is also a ['total'] key that contains the total amount of read and write usage.
     *
     * @return array<string, array<string, mixed>>
     *
     * @throws Exception
     */
    public static function getIOUsage(int $duration = 1): array
    {
    }

    /**
     * Returns an array of all the available network interfaces on the system
     * containing the current download and upload usage in Megabytes.
     * There is also a ['total'] key that contains the total amount of download
     * and upload
     *
     * @param  int  $duration  The buffer duration to fetch the data points
     * @return array<int|string, array<string, float|int>>
     *
     * @throws Exception
     */
    public static function getNetworkUsage(int $duration = 1): array
    {
    }

    /**
     * @template TDefault of string|null
     *
     * @param  TDefault  $default
     * @return ($default is null ? string|null : string)
     */
    public static function getEnv(string $name, ?string $default = null): ?string
    {
    }

    /**
     * Checks if the system is running on an ARM64 architecture.
     */
    public static function isArm64(): bool
    {
    }

    /**
     * Checks if the system is running on an ARMV7 architecture.
     */
    public static function isArmV7(): bool
    {
    }

    /**
     * Checks if the system is running on an ARM64 architecture.
     */
    public static function isArmV8(): bool
    {
    }

    /**
     * Checks if the system is running on an X86 architecture.
     */
    public static function isX86(): bool
    {
    }

    /**
     * Checks if the system is running on an PowerPC architecture.
     */
    public static function isPPC(): bool
    {
    }

    /**
     * Checks if the system is the passed architecture.
     * You should pass `System::X86`, `System::PPC`, `System::ARM` or an equivalent string.
     *
     *
     * @throws Exception
     */
    public static function isArch(string $arch): bool
    {
    }
}

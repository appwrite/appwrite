# Utopia System

> [!IMPORTANT]
> This repository is a read-only mirror of [`packages/system`](https://github.com/appwrite/appwrite/tree/main/packages/system) in [appwrite/appwrite](https://github.com/appwrite/appwrite). Development happens there — please open issues and pull requests against appwrite/appwrite.

![Total Downloads](https://img.shields.io/packagist/dt/utopia-php/system.svg)
[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://appwrite.io/discord)

Utopia System library is a simple and lite library to obtain information about the host's system, and provides an easy way to detect on which CPU architecture your code is running. This library is aiming to be as simple and easy to learn and use. This library is maintained by the [Appwrite team](https://appwrite.io).

Although this library is part of the [Utopia Framework](https://github.com/utopia-php/framework) project, it can be used as standalone with any other PHP project or framework that loads the `utopia` extension — see [System requirements](#system-requirements).

## Getting started

Install using Composer:
```bash
composer require utopia-php/system
```

Init in your application:
```php
<?php

require_once __DIR__ . '/../../vendor/autoload.php';

use Utopia\System\System;

echo System::getOS(); // prints "Linux" for example
echo System::getHostname(); // Your hostname
echo System::getArch(); // x86_64
echo System::getEnv('MY_ENV_VAR'); // test

echo System::isArm(); // bool
echo System::isPPC(); // bool
echo System::isX86(); // bool
```

## System requirements

Utopia System requires PHP 8.4 or later and the `utopia` extension (`ext-utopia`, built from
[`crates/extension`](https://github.com/appwrite/appwrite/tree/main/crates/extension) in
appwrite/appwrite). `Utopia\System\System` comes from the extension; this package holds its
signatures for static analysis and editors (`stubs/`) and the tests. 0.11.x is the last release with
the class in PHP.

## Supported methods

`System::getMemory()` returns the effective memory capacity in MiB, rounded down.
On Linux, it reads cgroup v2 `memory.max` or cgroup v1 `memory.limit_in_bytes`
from the standard container mounts under `/sys/fs/cgroup`, capped at host RAM.
It falls back to `getMemoryTotal()` when a limit is missing, unreadable, or unlimited.
On macOS, it returns host RAM. Other operating systems throw an exception.
`getMemoryTotal()` continues to return host RAM.

|         | `getCPUCores` | `getCPUUsage` | `getMemoryTotal` | `getMemoryFree` | `getDiskTotal` | `getDiskFree` | `getIOUsage` | `getNetworkUsage` |
|---------|-------------|-------------------|----------------|---------------|--------------|-------------|------------|-----------------|
| Windows | ✅           |                   |                |               | ✅            | ✅           |            |                 |
| MacOS   | ✅           |                   | ✅              | ✅             | ✅            | ✅           |            |                 |
| Linux   | ✅           | ✅                 | ✅              | ✅             | ✅            | ✅           | ✅          | ✅               |

## Authors

**Eldad Fux**

+ [https://twitter.com/eldadfux](https://twitter.com/eldadfux)
+ [https://github.com/eldadfux](https://github.com/eldadfux)

**Torsten Dittmann**

+ [https://twitter.com/dittmanntorsten](https://twitter.com/dittmanntorsten)
+ [https://github.com/torstendittmann](https://github.com/torstendittmann)

## Copyright and license

The MIT License (MIT) [http://www.opensource.org/licenses/mit-license.php](http://www.opensource.org/licenses/mit-license.php)

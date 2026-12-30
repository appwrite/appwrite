<?php

/**
 * List of Appwrite Cloud Functions supported runtimes
 */

use Appwrite\Runtimes\Runtimes;
use Utopia\Config\Config;

$runtimes = new Runtimes('v2');

$allowList = Config::getParam('runtimes-enabled')['functions'];

$runtimes = $runtimes->getAll(true, $allowList);

return $runtimes;

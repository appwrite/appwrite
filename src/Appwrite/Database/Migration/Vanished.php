<?php

namespace Appwrite\Database\Migration;

/**
 * The source parent row a collection name or id is derived from no longer exists,
 * so it cannot be resolved to a destination name. Callers skip the entry: the
 * parent's own delete removed what it owned.
 */
final class Vanished extends \Exception
{
}

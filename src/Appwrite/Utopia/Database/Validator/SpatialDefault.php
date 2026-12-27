<?php

namespace Appwrite\Utopia\Database\Validator;

use Utopia\Database\Validator\Spatial;

/** Schema defaults take coordinate arrays even when the spatial value is valid WKT. */
class SpatialDefault extends Spatial
{
    private bool $validWkt = false;

    public function isValid(mixed $value): bool
    {
        $valid = parent::isValid($value);
        $this->validWkt = $valid && \is_string($value);

        return $valid && !$this->validWkt;
    }

    public function getDescription(): string
    {
        return $this->validWkt ? 'Value must be an array of coordinates' : parent::getDescription();
    }
}

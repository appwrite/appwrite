<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Execution extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_EXECUTION);
    }

    /**
     * Normalize HTTP header values to the public string contract.
     */
    public function filter(Document $document): Document
    {
        foreach (['requestHeaders', 'responseHeaders'] as $attribute) {
            $headers = $document->getAttribute($attribute, []);
            if (!\is_array($headers)) {
                continue;
            }

            foreach ($headers as $index => $header) {
                if ($header instanceof Document) {
                    $header->setAttribute('value', $this->stringify($header->getAttribute('value')));
                    continue;
                }

                if (\is_array($header) && \array_key_exists('value', $header)) {
                    $header['value'] = $this->stringify($header['value']);
                    $headers[$index] = $header;
                }
            }

            $document->setAttribute($attribute, $headers);
        }

        return $document;
    }

    /**
     * Join multi-value headers and stringify scalars such as a numeric content-length.
     */
    private function stringify(mixed $value): string
    {
        if (\is_array($value)) {
            return \implode(', ', \array_map($this->stringify(...), $value));
        }

        if (\is_bool($value)) {
            return $value ? 'true' : 'false';
        }

        if (\is_scalar($value)) {
            return (string) $value;
        }

        return '';
    }
}

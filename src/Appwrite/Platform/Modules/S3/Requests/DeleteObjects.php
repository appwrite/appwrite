<?php

namespace Appwrite\Platform\Modules\S3\Requests;

use Appwrite\Extend\Exception as AppwriteException;

/**
 * Parser for S3 DeleteObjects request bodies.
 *
 * Keys are read directly from `<Object><Key>` elements via DOM so XML entities
 * (including `&apos;`), CDATA sections, namespace-prefixed elements, and
 * significant leading or trailing whitespace are preserved verbatim. Malformed
 * XML or an `<Object>` without a non-empty `<Key>` is rejected rather than
 * silently returning an empty delete list.
 */
class DeleteObjects
{
    /**
     * @return array{keys: list<string>, quiet: bool}
     */
    public static function parse(string $body): array
    {
        if (\trim($body) === '') {
            throw self::malformed();
        }

        $document = new \DOMDocument();
        $previous = \libxml_use_internal_errors(true);
        try {
            $loaded = $document->loadXML($body, LIBXML_NONET);
        } finally {
            \libxml_clear_errors();
            \libxml_use_internal_errors($previous);
        }

        if (!$loaded || $document->doctype !== null) {
            throw self::malformed();
        }

        $root = $document->documentElement;
        if (!$root instanceof \DOMElement || $root->localName !== 'Delete') {
            throw self::malformed();
        }

        $keys = [];
        $quiet = false;

        foreach ($root->childNodes as $child) {
            if (!$child instanceof \DOMElement) {
                continue;
            }

            if ($child->localName === 'Quiet') {
                $value = \strtolower(\trim($child->textContent));
                if ($value === 'true') {
                    $quiet = true;
                } elseif ($value === 'false') {
                    $quiet = false;
                } else {
                    throw self::malformed();
                }
            } elseif ($child->localName === 'Object') {
                $keys[] = self::parseObjectKey($child);
            }
        }

        return [
            'keys' => $keys,
            'quiet' => $quiet,
        ];
    }

    private static function parseObjectKey(\DOMElement $object): string
    {
        $key = null;

        foreach ($object->childNodes as $child) {
            if (!$child instanceof \DOMElement || $child->localName !== 'Key') {
                continue;
            }

            if ($key !== null) {
                throw self::malformed();
            }

            foreach ($child->childNodes as $grandchild) {
                if ($grandchild instanceof \DOMElement) {
                    throw self::malformed();
                }
            }

            $key = $child->textContent;
        }

        if ($key === null || $key === '') {
            throw self::malformed();
        }

        return $key;
    }

    private static function malformed(): AppwriteException
    {
        return new AppwriteException(AppwriteException::GENERAL_ARGUMENT_INVALID, 'Malformed DeleteObjects XML. Each Object needs a non-empty Key.');
    }
}

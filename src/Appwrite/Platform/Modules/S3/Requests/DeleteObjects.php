<?php

namespace Appwrite\Platform\Modules\S3\Requests;

use Appwrite\Extend\Exception as AppwriteException;

/**
 * Parser for DeleteObjects request bodies.
 *
 * Uses DOMDocument so XML entities (such as `&apos;`), CDATA sections,
 * namespace prefixes, and leading or trailing whitespace inside `<Key>` are
 * handled according to XML rules instead of regex approximations.
 */
class DeleteObjects
{
    /**
     * @return array{keys: array<int, string>, quiet: bool}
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

        $root = $document->documentElement;
        if (!$loaded || $document->doctype !== null || $root === null || $root->localName !== 'Delete') {
            throw self::malformed();
        }

        $keys = [];
        $quiet = false;

        foreach ($root->childNodes as $child) {
            if (!$child instanceof \DOMElement) {
                continue;
            }

            if ($child->localName === 'Quiet') {
                $quiet = self::parseQuiet($child);
                continue;
            }

            if ($child->localName === 'Object') {
                $keys[] = self::parseKey($child);
                continue;
            }

            throw self::malformed();
        }

        return [
            'keys' => $keys,
            'quiet' => $quiet,
        ];
    }

    private static function parseKey(\DOMElement $object): string
    {
        $key = null;

        foreach ($object->childNodes as $child) {
            if (!$child instanceof \DOMElement) {
                continue;
            }
            if ($child->localName !== 'Key') {
                continue;
            }
            if ($key !== null || self::hasElementChild($child)) {
                throw self::malformed();
            }

            $key = $child->textContent;
        }

        if ($key === null || $key === '') {
            throw self::malformed();
        }

        return $key;
    }

    private static function parseQuiet(\DOMElement $element): bool
    {
        if (self::hasElementChild($element)) {
            throw self::malformed();
        }

        return match (\strtolower(\trim($element->textContent))) {
            'true' => true,
            'false' => false,
            default => throw self::malformed(),
        };
    }

    private static function hasElementChild(\DOMElement $element): bool
    {
        foreach ($element->childNodes as $child) {
            if ($child instanceof \DOMElement) {
                return true;
            }
        }

        return false;
    }

    private static function malformed(): AppwriteException
    {
        return new AppwriteException(AppwriteException::GENERAL_ARGUMENT_INVALID, 'Malformed DeleteObjects XML. Each Object needs a Key.');
    }
}

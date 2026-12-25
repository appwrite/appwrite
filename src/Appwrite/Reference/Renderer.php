<?php

namespace Appwrite\Reference;

use Appwrite\Extend\Exception;
use Utopia\Database\Document;

/**
 * Renders templated resource references — e.g. `database/{request.databaseId}`
 * — by substituting `{namespace.key}` placeholders from the per-request
 * context (request params, response payload, user, project, …). One renderer
 * is bound to one context and reused across the labels that need it.
 */
class Renderer
{
    public function __construct(private readonly Document $context)
    {
    }

    public function render(string $template): string
    {
        if ($template === '' || !str_contains($template, '{')) {
            return $template;
        }

        $fallback = self::asArray($this->context->getAttribute('response', []));

        foreach (self::placeholders($template) as $match) {
            $find = '{' . $match . '}';
            $parts = explode('.', $match, 2);
            if (count($parts) !== 2) {
                throw new Exception(Exception::GENERAL_SERVER_ERROR, "Invalid resource reference template: {$template}");
            }

            [$namespace, $key] = $parts;
            $bag = self::asArray($this->context->getAttribute($namespace, $fallback));
            if (!array_key_exists($key, $bag)) {
                continue;
            }

            $value = $bag[$key];
            if (!is_string($value)) {
                if (is_array($value)) {
                    $value = json_encode($value);
                } elseif (is_object($value) && method_exists($value, '__toString')) {
                    $value = (string) $value;
                } elseif (is_scalar($value)) {
                    $value = (string) $value;
                } else {
                    throw new Exception(Exception::GENERAL_SERVER_ERROR, "Cannot stringify reference value: {$template}");
                }
            }

            $template = str_replace($find, $value, $template);
        }

        return $template;
    }

    /**
     * @return array<string, mixed>
     */
    /**
     * @return array<string> the text of every non-empty `{...}` in the template
     */
    private static function placeholders(string $template): array
    {
        $placeholders = [];
        $open = strpos($template, '{');

        while ($open !== false) {
            $close = strpos($template, '}', $open + 1);
            if ($close === false) {
                break;
            }

            if ($close === $open + 1) {
                $open = strpos($template, '{', $open + 1);
                continue;
            }

            $placeholders[] = substr($template, $open + 1, $close - $open - 1);
            $open = strpos($template, '{', $close + 1);
        }

        return $placeholders;
    }

    private static function asArray(mixed $value): array
    {
        if (is_array($value)) {
            return $value;
        }
        if ($value instanceof Document) {
            return $value->getArrayCopy();
        }
        if (is_object($value)) {
            return (array) $value;
        }
        return [];
    }
}

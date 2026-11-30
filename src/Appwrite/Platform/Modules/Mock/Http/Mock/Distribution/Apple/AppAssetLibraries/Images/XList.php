<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Distribution\Apple\AppAssetLibraries\Images;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Mock\Http\Mock\Distribution\Apple\Base;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Cache\Cache;
use Utopia\System\System;
use Utopia\Validator\Assoc;
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class XList extends Base
{
    private const array ALLOWED_QUERY = [
        'filter' => ['referenceName', 'category', 'state', 'id'],
    ];

    public static function getName(): string
    {
        return 'listDistributionAppleAssetLibraryImages';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath(self::PREFIX . '/v1/appAssetLibraries/:libraryId/images')
            ->desc('List App Store Connect asset library images')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->param('libraryId', '', new Text(64), 'Asset library ID.')
            ->param('filter', [], new Assoc(), 'Filters, as `filter[referenceName]`, `filter[category]`, `filter[state]` or `filter[id]`, each a comma separated list.', true)
            ->param('limit', 50, new Range(1, 200), 'Maximum number of images to return.', true)
            ->inject('request')
            ->inject('response')
            ->inject('cache')
            ->callback($this->action(...));
    }

    /**
     * @param array<string, mixed> $filter
     */
    public function action(string $libraryId, array $filter, int $limit, Request $request, Response $response, Cache $cache): void
    {
        $isDevelopment = System::getEnv('_APP_ENV', 'production') === 'development';

        if (!$isDevelopment) {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $key = $this->authorize($request, $response, $cache);

        if ($key === null) {
            return;
        }

        $appId = $this->imageLibraryApp($cache, $libraryId);

        if ($appId === null || !$this->owns($cache, $key['issuerId'], $appId)) {
            $this->notFound($response, self::IMAGE_TYPE_LIBRARY, $libraryId);
            return;
        }

        $filters = [];

        foreach (\array_intersect_key($filter, \array_flip(self::ALLOWED_QUERY['filter'])) as $name => $values) {
            if (!\is_string($values)) {
                $this->error(
                    $response,
                    Response::STATUS_CODE_BAD_REQUEST,
                    self::CODE_PARAMETER_INVALID,
                    'A parameter has an invalid value',
                    "The filter '{$name}' must be a comma separated list.",
                    ['parameter' => "filter[{$name}]"],
                );

                return;
            }

            $filters[$name] = \explode(',', $values);
        }

        $data = [];

        foreach ($this->libraryImages($cache, $libraryId) as $imageId) {
            $image = $this->image($cache, $imageId);

            if ($image === null) {
                continue;
            }

            if ($image['attributes']['state'] === self::IMAGE_UPLOAD_COMPLETE) {
                $image = $this->imageSettle($cache, $image);
            }

            $resource = $this->imageResource($image);

            if (!$this->matches($resource, $filters)) {
                continue;
            }

            $data[] = $resource;

            if (\count($data) === $limit) {
                break;
            }
        }

        $this->respond($response, [
            'data' => $data,
            'links' => ['self' => $this->link($request)],
            'meta' => ['paging' => ['total' => \count($data), 'limit' => $limit]],
        ]);
    }

    /**
     * @param array<string, mixed> $resource
     * @param array<string, list<string>> $filters
     */
    private function matches(array $resource, array $filters): bool
    {
        foreach ($filters as $name => $values) {
            $value = $name === 'id' ? $resource['id'] : ($resource['attributes'][$name] ?? null);

            if (!\in_array($value, $values, true)) {
                return false;
            }
        }

        return true;
    }
}

<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Distribution\Apple\AppAssetLibraryRefData;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Mock\Http\Mock\Distribution\Apple\Base;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Cache\Cache;
use Utopia\System\System;
use Utopia\Validator\Assoc;

class XList extends Base
{
    private const string TYPE = 'appAssetLibraryRefData';

    private const array ALLOWED_QUERY = [
        'fields' => [self::TYPE],
    ];

    private const string ID = '1';

    private const string PLACEMENT_TYPE = 'APP_SCREENSHOT';

    private const string CATEGORY = 'APP_SCREENSHOTS_AND_PREVIEWS';

    private const string FEATURE = 'APP_STORE_VERSIONS';

    private const int MAX_COUNT = 10;

    private const int MAX_FILE_SIZE = 524288000;

    private const array GROUPS = [
        'IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE' => [
            'displayClassId' => 'IPHONE',
            'specs' => [
                ['specId' => 'f56c777c-99ea-5760-97ae-27c5f8cbb801', 'width' => 1320, 'height' => 2868],
                ['specId' => 'f56c777c-99ea-5760-97ae-27c5f8cbb802', 'width' => 2868, 'height' => 1320],
                ['specId' => 'f56c777c-99ea-5760-97ae-27c5f8cbb884', 'width' => 1290, 'height' => 2796],
                ['specId' => 'f56c777c-99ea-5760-97ae-27c5f8cbb885', 'width' => 2796, 'height' => 1290],
            ],
        ],
        'IPAD_PRO_LARGE_PROFILE' => [
            'displayClassId' => 'IPAD',
            'specs' => [
                ['specId' => 'a1b2c3d4-0000-4000-8000-000000002064', 'width' => 2064, 'height' => 2752],
                ['specId' => 'a1b2c3d4-0000-4000-8000-000000002752', 'width' => 2752, 'height' => 2064],
                ['specId' => 'a1b2c3d4-0000-4000-8000-000000002048', 'width' => 2048, 'height' => 2732],
                ['specId' => 'a1b2c3d4-0000-4000-8000-000000002732', 'width' => 2732, 'height' => 2048],
            ],
        ],
    ];

    public static function getName(): string
    {
        return 'listDistributionAppleAssetLibraryRefData';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath(self::PREFIX . '/v1/appAssetLibraryRefData')
            ->desc('List App Store Connect asset library reference data')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->param('fields', [], new Assoc(), 'Sparse fieldsets, as `fields[appAssetLibraryRefData]`.', true)
            ->inject('request')
            ->inject('response')
            ->inject('cache')
            ->callback($this->action(...));
    }

    /**
     * @param array<string, mixed> $fields
     */
    public function action(array $fields, Request $request, Response $response, Cache $cache): void
    {
        $isDevelopment = System::getEnv('_APP_ENV', 'production') === 'development';

        if (!$isDevelopment) {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $key = $this->authorize($request, $response, $cache);

        if ($key === null) {
            return;
        }

        $fields = \array_intersect_key($fields, \array_flip(self::ALLOWED_QUERY['fields']));

        $this->respond($response, [
            'data' => [[
                'type' => self::TYPE,
                'id' => self::ID,
                'attributes' => $this->select($this->attributes(), $fields, self::TYPE),
            ]],
            'links' => ['self' => $this->link($request)],
            'meta' => ['paging' => ['total' => 1, 'limit' => 50]],
        ]);
    }

    /**
     * @return array<string, mixed>
     */
    private function attributes(): array
    {
        $imageSpecs = [];
        $mappings = [];
        $profileGroups = [];

        foreach (self::GROUPS as $group => $definition) {
            $specIds = [];

            foreach ($definition['specs'] as $spec) {
                $specIds[] = $spec['specId'];
                $imageSpecs[] = [
                    'specId' => $spec['specId'],
                    'shortName' => 'i' . $spec['width'] . 'x' . $spec['height'] . 'a0',
                    'dimensions' => [
                        'minWidth' => $spec['width'],
                        'maxWidth' => $spec['width'],
                        'minHeight' => $spec['height'],
                        'maxHeight' => $spec['height'],
                    ],
                    'compatiblePlacementTypes' => [self::PLACEMENT_TYPE],
                    'alphaAllowed' => false,
                    'fileExtensions' => ['.jpg', '.jpeg', '.png'],
                    'mimeTypes' => ['image/jpeg', 'image/png'],
                    'maxFileSize' => self::MAX_FILE_SIZE,
                    'universalAsset' => false,
                ];
            }

            $mappings[] = ['placementGroupId' => $group, 'specs' => $specIds];
            $profileGroups[] = ['placementProfileGroupId' => $group, 'platform' => 'IOS', 'displayClassId' => $definition['displayClassId']];
        }

        return [
            'features' => [[
                'featureId' => self::FEATURE,
                'placementPolicies' => [[
                    'placementTypes' => [self::PLACEMENT_TYPE],
                    'groupLimits' => [['groupIds' => \array_keys(self::GROUPS), 'maxCount' => self::MAX_COUNT]],
                ]],
            ]],
            'placementProfileGroups' => $profileGroups,
            'imageSpecs' => $imageSpecs,
            'placementTypes' => [[
                'placementTypeId' => self::PLACEMENT_TYPE,
                'acceptsAssetCategories' => [self::CATEGORY],
                'specMappings' => $mappings,
            ]],
        ];
    }
}

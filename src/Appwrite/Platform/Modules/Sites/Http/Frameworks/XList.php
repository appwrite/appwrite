<?php

namespace Appwrite\Platform\Modules\Sites\Http\Frameworks;

use Appwrite\Functions\Runtimes;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\SiteFrameworks;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;

class XList extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'listFrameworks';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/sites/frameworks')
            ->desc('List frameworks')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_SITES)
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'frameworks',
                name: 'listFrameworks',
                description: <<<EOT
                Get a list of all frameworks that are currently available on the server instance.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_FRAMEWORK_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new SiteFrameworks(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', SiteFrameworks::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(bool $includeTotal, array $queries, Response $response)
    {
        $frameworks = $this->frameworks();

        $list = new StaticList('frameworks', SiteFrameworks::attributes(), \array_map(
            fn (array $framework): Document => new Document([
                '$id' => $framework['key'],
                'key' => $framework['key'],
                'name' => $framework['name'],
                'buildRuntime' => $framework['buildRuntime'],
                'runtimes' => $framework['runtimes'],
            ]),
            \array_values($frameworks),
        ));

        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        // Adapters are nested objects, so they are not queryable and are attached after the query.
        foreach ($documents as $document) {
            $document->setAttribute('adapters', $frameworks[$document->getId()]['adapters'] ?? []);
        }

        $response->dynamic(new Document([
            'total' => $total,
            'frameworks' => $documents,
        ]), Response::MODEL_FRAMEWORK_LIST);
    }

    /**
     * The configured frameworks by key, limited to the runtimes this server allows.
     *
     * @return array<string, array<string, mixed>>
     */
    private function frameworks(): array
    {
        $frameworks = [];
        $allowList = Runtimes::allowList(System::getEnv('_APP_SITES_RUNTIMES', ''));
        $catalog = Config::getParam('runtimes', []);
        $stages = RuntimeStages::current();
        $now = new \DateTimeImmutable();

        foreach (Config::getParam('frameworks') as $framework) {
            $framework['adapters'] = \array_values($framework['adapters'] ?? []);

            if (!empty($framework['runtimes'])) {
                // Only versions that are enabled and not deprecated can be picked for a new site.
                $runtimes = empty($allowList) ? $framework['runtimes'] : \array_filter(
                    $framework['runtimes'],
                    fn ($runtime) => \in_array($runtime, $allowList, true)
                );
                $framework['runtimes'] = $stages->selectable($runtimes, $now);

                // Drop frameworks that have no build runtimes left.
                if (empty($framework['runtimes'])) {
                    continue;
                }

                // A default that can't be picked falls back to the newest version of its runtime that can.
                $framework['buildRuntime'] = Runtimes::resolve($framework['buildRuntime'] ?? '', $catalog, $framework['runtimes'])
                    ?? Runtimes::latest($catalog[$framework['runtimes'][0]]['key'] ?? '', $catalog, $framework['runtimes'])
                    ?? $framework['runtimes'][0];
            }

            $frameworks[$framework['key']] = $framework;
        }

        return $frameworks;
    }
}

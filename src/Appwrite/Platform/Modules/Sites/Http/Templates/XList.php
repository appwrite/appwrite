<?php

namespace Appwrite\Platform\Modules\Sites\Http\Templates;

use Appwrite\Functions\Runtimes;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\SiteTemplates;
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
        return 'listTemplates';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/sites/templates')
            ->desc('List templates')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_SITES)
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'templates',
                name: 'listTemplates',
                description: <<<EOT
                List available site templates. You can use template details in [createSite](/docs/references/cloud/server-nodejs/sites#create) method.
                EOT,
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_TEMPLATE_SITE_LIST,
                    )
                ]
            ))
            ->param('queries', [], new SiteTemplates(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', SiteTemplates::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(array $queries, bool $includeTotal, Response $response)
    {
        $templates = [];
        foreach (Config::getParam('templates-site', []) as $template) {
            $templates[$template['key']] = $this->withSelectableRuntimes($template);
        }

        // Best templates first, as before queries were supported
        \uasort($templates, fn (array $a, array $b) => $b['score'] <=> $a['score']);

        $list = new StaticList('templates', SiteTemplates::attributes(), \array_map(
            fn (array $template) => new Document([
                '$id' => $template['key'],
                'key' => $template['key'],
                'name' => $template['name'],
                'useCases' => $template['useCases'],
                'frameworks' => \array_column($template['frameworks'], 'key'),
            ]),
            \array_values($templates),
        ));
        ['documents' => $matches, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document([
            'templates' => \array_map(fn (Document $match) => $templates[$match->getId()], $matches),
            'total' => $total,
        ]), Response::MODEL_TEMPLATE_SITE_LIST);
    }

    /**
     * Each framework's default build runtime, moved off a version that can no longer be picked.
     *
     * @param array<string, mixed> $template
     * @return array<string, mixed>
     */
    private function withSelectableRuntimes(array $template): array
    {
        $stages = RuntimeStages::current();
        $catalog = Config::getParam('runtimes', []);
        $enabled = Runtimes::allowList(System::getEnv('_APP_SITES_RUNTIMES', ''));
        $now = new \DateTimeImmutable();

        foreach ($template['frameworks'] as &$framework) {
            $framework['buildRuntime'] = $stages->pick($framework['buildRuntime'], $catalog, $enabled, $now);
        }
        unset($framework);

        return $template;
    }
}

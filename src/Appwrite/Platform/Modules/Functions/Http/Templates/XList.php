<?php

namespace Appwrite\Platform\Modules\Functions\Http\Templates;

use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\FunctionTemplates;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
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
            ->setHttpPath('/v1/functions/templates')
            ->desc('List templates')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'templates',
                name: 'listTemplates',
                description: <<<EOT
                List available function templates. You can use template details in [createFunction](/docs/references/cloud/server-nodejs/functions#create) method.
                EOT,
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_TEMPLATE_FUNCTION_LIST,
                    )
                ]
            ))
            ->param('queries', [], new FunctionTemplates(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', FunctionTemplates::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(array $queries, bool $includeTotal, Response $response)
    {
        $stages = RuntimeStages::current();
        $now = new \DateTimeImmutable();

        $templates = [];
        foreach (Config::getParam('templates-function', []) as $template) {
            // Deprecated versions can't be picked for a new function, and a template left with none isn't listed.
            $selectable = $stages->selectable(\array_column($template['runtimes'], 'name'), $now);
            $template['runtimes'] = \array_values(\array_filter($template['runtimes'], fn (array $runtime): bool => \in_array($runtime['name'], $selectable, true)));
            if ($template['runtimes'] === []) {
                continue;
            }
            $templates[$template['id']] = $template;
        }

        // Best templates first, as before queries were supported
        \uasort($templates, fn (array $a, array $b) => $b['score'] <=> $a['score']);

        $list = new StaticList('templates', FunctionTemplates::attributes(), \array_map(
            fn (array $template) => new Document([
                '$id' => $template['id'],
                'id' => $template['id'],
                'name' => $template['name'],
                'useCases' => $template['useCases'],
                'runtimes' => \array_column($template['runtimes'], 'name'),
            ]),
            \array_values($templates),
        ));
        ['documents' => $matches, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document([
            'templates' => \array_map(fn (Document $match) => $templates[$match->getId()], $matches),
            'total' => $total,
        ]), Response::MODEL_TEMPLATE_FUNCTION_LIST);
    }
}

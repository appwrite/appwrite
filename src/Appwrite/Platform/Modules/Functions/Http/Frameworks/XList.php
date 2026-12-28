<?php

namespace Appwrite\Platform\Modules\Functions\Http\Frameworks;

use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\FunctionFrameworks;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Attribute;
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
        return 'listFunctionFrameworks';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/functions/frameworks')
            ->desc('List frameworks')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'frameworks',
                name: 'listFrameworks',
                description: <<<EOT
                List the web frameworks functions can run on this server, such as Express, with the runtimes each one supports.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_FUNCTION_FRAMEWORK_LIST,
                    )
                ]
            ))
            ->param('queries', [], new FunctionFrameworks(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', FunctionFrameworks::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(array $queries, bool $includeTotal, Response $response)
    {
        $list = new StaticList('frameworks', [
            ...FunctionFrameworks::attributes(),
            Attribute::string(key: 'entrypoint', size: 2048),
            Attribute::string(key: 'installCommand', size: 2048),
        ], $this->frameworks());

        ['documents' => $frameworks, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document([
            'total' => $total,
            'frameworks' => $frameworks,
        ]), Response::MODEL_FUNCTION_FRAMEWORK_LIST);
    }

    /**
     * The configured frameworks, limited to the runtimes this server allows.
     *
     * @return list<Document>
     */
    private function frameworks(): array
    {
        $allowList = \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_FUNCTIONS_RUNTIMES', ''))));

        $frameworks = [];
        foreach (Config::getParam('functionFrameworks', []) as $framework) {
            $runtimes = $framework['runtimes'];
            if (!empty($allowList)) {
                $runtimes = \array_values(\array_filter(
                    $runtimes,
                    fn (string $runtime): bool => \in_array($runtime, $allowList, true)
                ));

                if (empty($runtimes)) {
                    continue;
                }
            }

            // Deprecated versions can't be picked for a new function.
            $runtimes = RuntimeStages::current()->selectable($runtimes, new \DateTimeImmutable());
            if (empty($runtimes)) {
                continue;
            }

            $frameworks[] = new Document([
                '$id' => $framework['key'],
                'key' => $framework['key'],
                'name' => $framework['name'],
                'runtimes' => $runtimes,
                'entrypoint' => $framework['entrypoint'],
                'installCommand' => $framework['installCommand'],
            ]);
        }

        return $frameworks;
    }
}

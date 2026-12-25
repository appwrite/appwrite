<?php

namespace Appwrite\Platform\Modules\Console\Http\OAuth2Providers;

use Appwrite\Platform\Modules\Project\Http\Project\OAuth2\Base as OAuth2Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\ConsoleOAuth2Providers;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Validator;
use Utopia\Validator\WhiteList;

class XList extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'listOAuth2Providers';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/console/oauth2-providers')
            ->desc('List OAuth2 providers')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('sdk', new Method(
                namespace: 'console',
                group: 'console',
                name: 'listOAuth2Providers',
                description: 'List all OAuth2 providers supported by the Appwrite server, along with the parameters required to configure each provider. The response excludes mock providers but includes sandbox providers.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_CONSOLE_OAUTH2_PROVIDER_LIST,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new ConsoleOAuth2Providers(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', ConsoleOAuth2Providers::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response): void
    {
        $providers = self::providers();
        $list = new StaticList('providers', ConsoleOAuth2Providers::attributes(), \array_map(
            fn (string $providerId) => new Document(['$id' => $providerId]),
            \array_keys($providers),
        ));
        ['documents' => $matches, 'total' => $total] = $list->find($queries, $includeTotal);

        // Parameters are described only for the matches, since each one builds an update action
        $documents = \array_map(fn (Document $match) => new Document([
            '$id' => $match->getId(),
            'parameters' => self::describe(new ($providers[$match->getId()])()),
        ]), $matches);

        $response->dynamic(new Document([
            'total' => $total,
            'oAuth2Providers' => $documents,
        ]), Response::MODEL_CONSOLE_OAUTH2_PROVIDER_LIST);
    }

    /** @return array<string, class-string<OAuth2Base>> */
    private static function providers(): array
    {
        $providersConfig = Config::getParam('oAuthProviders', []);
        $actions = OAuth2Base::getProviderActions();

        $providers = [];
        foreach ($providersConfig as $providerId => $config) {
            $updateClass = $actions[$providerId] ?? null;
            if ($updateClass === null) {
                continue;
            }
            if (!($config['enabled'] ?? false)) {
                continue;
            }
            if ($config['mock'] ?? false) {
                continue;
            }

            $providers[$providerId] = $updateClass;
        }

        return $providers;
    }

    /**
     * Public parameter metadata for the Rust Console reader.
     *
     * @return list<array<string, mixed>>
     */
    public static function catalog(): array
    {
        $catalog = [];
        foreach (self::providers() as $id => $update) {
            $catalog[] = [
                '$id' => $id,
                'parameters' => self::describe(new $update()),
            ];
        }

        return $catalog;
    }

    /**
     * Adds each field's type, allowed values and item limit, matching what the
     * update endpoint accepts, so the form always sends what the server accepts.
     *
     * @return array<int, array<string, mixed>>
     */
    private static function describe(OAuth2Base $update): array
    {
        $params = $update->getParams();
        $parameters = [];
        foreach ($update::getParameters() as $parameter) {
            $validator = $params[$parameter['$id']]['validator'] ?? null;
            if (!$validator instanceof Validator) {
                throw new \LogicException('OAuth2 field "' . $parameter['$id'] . '" is not a param of ' . $update::class);
            }
            if ($validator instanceof Nullable) {
                $validator = $validator->getValidator();
            }

            $type = $validator->getType();
            if ($validator->isArray()) {
                $type = Validator::TYPE_ARRAY;
            }
            if ($validator instanceof ArrayList) {
                $validator = $validator->getValidator();
                if ($validator instanceof Nullable) {
                    $validator = $validator->getValidator();
                }
            }

            $parameters[] = \array_merge($parameter, [
                'type' => $type,
                'values' => $validator instanceof WhiteList ? \array_values($validator->getList()) : [],
                'max' => $parameter['max'] ?? 0,
            ]);
        }

        return $parameters;
    }
}

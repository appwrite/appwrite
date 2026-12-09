<?php

namespace Appwrite\Platform\Modules\Console\Http\OAuth2Providers;

use Appwrite\Platform\Modules\Project\Http\Project\OAuth2\Base as OAuth2Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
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
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, Response $response): void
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

            $providers[] = new Document([
                '$id' => $providerId,
                'parameters' => $this->describe(new $updateClass()),
            ]);
        }

        $response->dynamic(new Document([
            'total' => $includeTotal ? \count($providers) : 0,
            'oAuth2Providers' => $providers,
        ]), Response::MODEL_CONSOLE_OAUTH2_PROVIDER_LIST);
    }

    /**
     * Adds each field's type, allowed values and item limit, matching what the
     * update endpoint accepts, so the form always sends what the server accepts.
     *
     * @return array<int, array<string, mixed>>
     */
    private function describe(OAuth2Base $update): array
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

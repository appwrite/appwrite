<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\OAuth2;

use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\OAuth2Providers;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class XList extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'listProjectOAuth2';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/project/oauth2')
            ->desc('List project OAuth2 providers')
            ->groups(['api', 'project'])
            ->label('scope', 'project.oauth2.read')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'oauth2',
                name: 'listOAuth2Providers',
                description: <<<EOT
                Get a list of all OAuth2 providers supported by the server, along with the project's configuration for each. Credential fields are write-only and always returned empty.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_OAUTH2_PROVIDER_LIST,
                    )
                ]
            ))
            ->param('queries', [], new OAuth2Providers(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', OAuth2Providers::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->inject('response')
            ->inject('project')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(
        array $queries,
        bool $includeTotal,
        Response $response,
        Document $project,
    ): void {
        $providers = Config::getParam('oAuthProviders', []);
        $actions = Base::getProviderActions();

        $documents = [];
        foreach ($providers as $providerId => $config) {
            $updateClass = $actions[$providerId] ?? null;
            if ($updateClass === null) {
                continue;
            }

            if (!($config['enabled'] ?? false)) {
                // Disabled by Appwrite configuration, exclude from response
                continue;
            }

            $action = new $updateClass();
            $provider = $action->buildReadResponse($project);
            $documents[$provider->getId()] = $provider;
        }

        // Providers have different credential fields, so the list holds the shared ones and the matches map back to the full provider.
        $list = new StaticList('providers', OAuth2Providers::attributes(), \array_map(
            fn (Document $provider) => new Document([
                '$id' => $provider->getId(),
                'enabled' => (bool) $provider->getAttribute('enabled'),
            ]),
            \array_values($documents),
        ));
        ['documents' => $matches, 'total' => $total] = $list->find($queries, $includeTotal);

        $documents = \array_map(fn (Document $match) => $documents[$match->getId()], $matches);

        $response->dynamic(new Document([
            'total' => $total,
            'providers' => $documents,
        ]), Response::MODEL_OAUTH2_PROVIDER_LIST);
    }
}

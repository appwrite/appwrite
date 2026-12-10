<?php

namespace Appwrite\Platform\Modules\Projects\Http\Projects;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\URL;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProject';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/projects/:projectId')
            ->desc('Update project')
            ->groups(['api', 'projects'])
            ->label('scope', 'projects.write')
            ->label('audits.event', 'projects.update')
            ->label('audits.resource', 'project/{request.projectId}')
            ->param('projectId', '', new UID(), 'Project unique ID.')
            ->param('name', null, new Text(128), 'Project name. Max length: 128 chars.')
            ->param('description', null, new Nullable(new Text(256)), 'Project description. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('logo', null, new Nullable(new Text(1024)), 'Project logo. By default, the current value is kept.', true)
            ->param('url', null, new Nullable(new URL()), 'Project URL. By default, the current value is kept.', true)
            ->param('legalName', null, new Nullable(new Text(256)), 'Project legal name. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('legalCountry', null, new Nullable(new Text(256)), 'Project legal country. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('legalState', null, new Nullable(new Text(256)), 'Project legal state. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('legalCity', null, new Nullable(new Text(256)), 'Project legal city. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('legalAddress', null, new Nullable(new Text(256)), 'Project legal address. Max length: 256 chars. By default, the current value is kept.', true)
            ->param('legalTaxId', null, new Nullable(new Text(256)), 'Project legal tax ID. Max length: 256 chars. By default, the current value is kept.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->callback($this->action(...));
    }

    public function action(string $projectId, string $name, ?string $description, ?string $logo, ?string $url, ?string $legalName, ?string $legalCountry, ?string $legalState, ?string $legalCity, ?string $legalAddress, ?string $legalTaxId, Response $response, Database $dbForPlatform)
    {
        $project = $dbForPlatform->getDocument('projects', $projectId);

        if ($project->isEmpty()) {
            throw new Exception(Exception::PROJECT_NOT_FOUND);
        }

        $project = $dbForPlatform->updateDocument('projects', $project->getId(), $project
            ->setAttribute('name', $name)
            ->setAttribute('description', $description ?? $project->getAttribute('description', ''))
            ->setAttribute('logo', $logo ?? $project->getAttribute('logo', ''))
            ->setAttribute('url', $url ?? $project->getAttribute('url', ''))
            ->setAttribute('legalName', $legalName ?? $project->getAttribute('legalName', ''))
            ->setAttribute('legalCountry', $legalCountry ?? $project->getAttribute('legalCountry', ''))
            ->setAttribute('legalState', $legalState ?? $project->getAttribute('legalState', ''))
            ->setAttribute('legalCity', $legalCity ?? $project->getAttribute('legalCity', ''))
            ->setAttribute('legalAddress', $legalAddress ?? $project->getAttribute('legalAddress', ''))
            ->setAttribute('legalTaxId', $legalTaxId ?? $project->getAttribute('legalTaxId', ''))
            ->setAttribute('search', implode(' ', [$projectId, $name])));
        $dbForPlatform->purgeCachedDocument('projects', $project->getId());

        $response->dynamic($project, Response::MODEL_PROJECT);
    }
}

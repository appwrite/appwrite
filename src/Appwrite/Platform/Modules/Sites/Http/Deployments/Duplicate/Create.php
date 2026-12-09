<?php

namespace Appwrite\Platform\Modules\Sites\Http\Deployments\Duplicate;

use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Deployment\Deployments;
use Appwrite\Deployment\Environment;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Device;
use Utopia\System\System;
use Utopia\VCS\Adapter\Git\GitHub;
use Utopia\VCS\Exception\RepositoryNotFound;

class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createDuplicateDeployment';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/sites/:siteId/deployments/duplicate')
            ->desc('Create duplicate deployment')
            ->groups(['api', 'sites'])
            ->label('scope', 'sites.write')
            ->label('event', 'sites.[siteId].deployments.[deploymentId].update')
            ->label('audits.event', 'deployment.update')
            ->label('audits.resource', 'site/{request.siteId}')
            ->label('usage.resource', 'site/{request.siteId}')
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'deployments',
                name: 'createDuplicateDeployment',
                description: <<<EOT
                Create a new build for an existing site deployment. This endpoint allows you to rebuild a deployment with the updated site configuration, including its commands and output directory if they have been modified. The build process will be queued and executed asynchronously. The original deployment's code will be preserved and used for the new build.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_ACCEPTED,
                        model: Response::MODEL_DEPLOYMENT,
                    )
                ]
            ))
            ->param('siteId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Site ID.', false, ['dbForProject'])
            ->param('deploymentId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Deployment ID.', false, ['dbForProject'])
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('queueForEvents')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('deviceForSites')
            ->inject('vcsFactory')
            ->inject('authorization')
            ->inject('bus')
            ->inject('platform')
            ->callback($this->action(...));
    }

    public function action(
        string $siteId,
        string $deploymentId,
        Request $request,
        Response $response,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        Event $queueForEvents,
        Deployments $deployments,
        int $buildTimeout,
        Device $deviceForSites,
        VcsFactory $vcsFactory,
        Authorization $authorization,
        Bus $bus,
        array $platform
    ) {
        $site = $dbForProject->getDocument('sites', $siteId);

        if ($site->isEmpty()) {
            throw new Exception(Exception::SITE_NOT_FOUND);
        }
        $deployment = $dbForProject->getDocument('deployments', $deploymentId);

        if ($deployment->isEmpty()) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
        }

        if (
            $deployment->getAttribute('resourceId') !== $site->getId()
            || $deployment->getAttribute('resourceType') !== 'sites'
        ) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
        }

        // Remote-source deployments (templates / VCS) re-fetch from the
        // coordinates persisted on the deployment, so a VCS redeploy picks up
        // the resource's current root directory. The source kept from their
        // build only serves downloads.
        $path = $deployment->getAttribute('sourcePath');
        $installationId = $deployment->getAttribute('installationId', '');
        $owner = $deployment->getAttribute('providerRepositoryOwner', '');
        $repository = $deployment->getAttribute('providerRepositoryName', '');
        $hasSource = ($owner === '' || $repository === '') && !empty($path) && $deviceForSites->exists($path);

        if (!$hasSource && ($owner === '' || $repository === '')) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
        }

        $deploymentId = Id::unique();

        $destination = '';
        if ($hasSource) {
            $destination = $deviceForSites->getPath($deploymentId . '.' . \pathinfo($path, PATHINFO_EXTENSION));
            $deviceForSites->copy($path, $destination);
        }

        $commands = [];

        if (!empty($site->getAttribute('installCommand', ''))) {
            $commands[] = $site->getAttribute('installCommand', '');
        }
        if (!empty($site->getAttribute('buildCommand', ''))) {
            $commands[] = $site->getAttribute('buildCommand', '');
        }

        // Cloning the source deployment's attributes onto the new one, with
        // its own $id and no $sequence, tells the service to create it fresh
        // rather than update the deployment being duplicated. A re-fetched
        // source starts unsized; its stat artifact reports the size.
        $deployment->removeAttribute('$sequence');
        $deployment->setAttributes([
            '$id' => $deploymentId,
            'sourcePath' => $destination,
            'sourceSize' => $hasSource ? $deployment->getAttribute('sourceSize', 0) : 0,
            'totalSize' => $hasSource ? $deployment->getAttribute('sourceSize', 0) : 0,
            'buildCommands' => \implode(' && ', $commands),
            'startCommand' => $site->getAttribute('startCommand', ''),
            'buildOutput' => $site->getAttribute('outputDirectory', ''),
            'adapter' => $site->getAttribute('adapter', ''),
            'fallbackFile' => $site->getAttribute('fallbackFile', ''),
            'screenshotLight' => '',
            'screenshotDark' => '',
            'buildStartedAt' => null,
            'buildEndedAt' => null,
            'buildDuration' => 0,
            'buildSize' => 0,
            'buildPath' => '',
            'buildLogs' => '',
            Environment::ATTRIBUTE => [],
            Environment::PENDING => false,
            'type' => $request->getHeaderLine('x-sdk-language') === 'cli' ? 'cli' : 'manual',
            // Not inherited: a redeploy always goes live, and the source's own
            // flag is unset by deactivateOthers() once anything newer builds.
            'activate' => true,
        ]);

        if ($hasSource) {
            $deployment = $deployments->createFromUpload($site, $deployment, $buildTimeout);
        } elseif ($installationId !== '') {
            $installation = $dbForPlatform->getDocument('installations', $installationId);

            // Reconnecting git can delete or strand the installation older deployments were built
            // through, so a site still connected to the repository redeploys through its own.
            // Repository IDs are only unique within a provider, so its repository URL must match too.
            $providerRepositoryId = $deployment->getAttribute('providerRepositoryId', '');
            if ($providerRepositoryId !== '' && $providerRepositoryId === $site->getAttribute('providerRepositoryId', '')) {
                $current = $dbForPlatform->getDocument('installations', $site->getAttribute('installationId', ''));
                if (
                    !$current->isEmpty()
                    && $vcsFactory->fromProvider($current->getAttribute('provider', ''))->getRepositoryUrl($owner, $repository) === $deployment->getAttribute('providerRepositoryUrl', '')
                ) {
                    $installation = $current;
                }
            }

            if ($installation->isEmpty()) {
                throw new Exception(Exception::INSTALLATION_NOT_FOUND);
            }

            $vcs = $vcsFactory->fromInstallation($installation);

            $deployment->setAttributes([
                'installationId' => $installation->getId(),
                'installationInternalId' => $installation->getSequence(),
            ]);

            $ref = $deployment->getAttribute('providerCommitHash') ?: $deployment->getAttribute('providerBranch');
            try {
                $deployment = $deployments->createFromVcs(
                    $site,
                    $deployment,
                    $buildTimeout,
                    $vcs,
                    $owner,
                    $repository,
                    $ref,
                    $site->getAttribute('providerRootDirectory', ''),
                );
            } catch (RepositoryNotFound) {
                throw new Exception(Exception::PROVIDER_REPOSITORY_NOT_FOUND);
            }
        } else {
            // Public template repo: providerBranch holds the resolved ref,
            // fetched commit-style since a branch-type clone breaks on tags.
            $deployment = $deployments->createFromRef(
                $site,
                $deployment,
                $buildTimeout,
                $owner,
                $repository,
                GitHub::CLONE_TYPE_COMMIT,
                $deployment->getAttribute('providerBranch', ''),
                $deployment->getAttribute('providerRootDirectory', ''),
            );
        }

        // Preview deployments for sites
        $sitesDomain = $platform['sitesDomain'];
        $domain = Id::unique() . "." . $sitesDomain;

        // TODO: (@Meldiron) Remove after 1.7.x migration
        $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
        $ruleId = $isMd5 ? md5($domain) : Id::unique();

        $rule = $authorization->skip(
            fn () => $dbForPlatform->createDocument('rules', new Document([
                '$id' => $ruleId,
                'projectId' => $project->getId(),
                'projectInternalId' => $project->getSequence(),
                'domain' => $domain,
                'type' => 'deployment',
                'trigger' => 'deployment',
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
                'deploymentResourceType' => 'site',
                'deploymentResourceId' => $site->getId(),
                'deploymentResourceInternalId' => $site->getSequence(),
                'status' => 'verified',
                'certificateId' => '',
                'owner' => 'Appwrite',
                'region' => $project->getAttribute('region')
            ]))
        );
        $bus->dispatch(new RuleCreated($rule->getArrayCopy()));

        $queueForEvents
            ->setParam('siteId', $site->getId())
            ->setParam('deploymentId', $deployment->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_ACCEPTED)
            ->dynamic($deployment, Response::MODEL_DEPLOYMENT);
    }
}

<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Database\Bootstrap;
use Appwrite\Database\Migration\Handles;
use Appwrite\Database\Migration\Relocation;
use Appwrite\Database\Migration\Unverified;
use Appwrite\Execution\Store as ExecutionStore;
use Appwrite\Migration\Migration;
use Redis;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception;
use Utopia\Database\PDO;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Pools\Group;
use Utopia\Registry\Registry;
use Utopia\Validator\Text;

class Migrate extends Action
{
    protected Redis $redis;

    public static function getName(): string
    {
        return 'migrate';
    }

    public function __construct()
    {
        $this
            ->desc('Migrate Appwrite to new version')
            ->param('version', APP_VERSION_STABLE, new Text(16), 'Version to migrate to.', true)
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('register')
            ->inject('authorization')
            ->inject('console')
            ->inject('pools')
            ->inject('cache')
            ->inject('executionStore')
            ->callback($this->action(...));
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @throws Exception
     */
    public function action(
        string $version,
        Database $dbForPlatform,
        callable $getProjectDB,
        Registry $register,
        Authorization $authorization,
        Document $console,
        Group $pools,
        Cache $cache,
        ExecutionStore $executionStore,
    ): void {

        if (!\array_key_exists($version, Migration::$versions)) {
            Console::error("No migration found for version $version.");
            Console::exit(1);
            return;
        }

        Console::success('Starting data migration to version ' . $version);

        $class = 'Appwrite\\Migration\\Version\\' . Migration::$versions[$version];

        /** @var Migration $migration */
        $migration = new $class();

        // Disable subquery filters that reference new schema columns not yet migrated
        $subQueries = [
            'subQueryAccountKeys',
            'subQueryAttributes',
            'subQueryAuthenticators',
            'subQueryChallenges',
            'subQueryDevKeys',
            'subQueryIndexes',
            'subQueryKeys',
            'subQueryMemberships',
            'subQueryOrganizationKeys',
            'subQueryPlatforms',
            'subQueryProjectVariables',
            'subQueryRenditions',
            'subQueryCaptions',
            'subQueryCaptionSegments',
            'subQueryRenditionSegments',
            'subQuerySessions',
            'subQueryTargets',
            'subQueryTokens',
            'subQueryTopicTargets',
            'subQueryVariables',
            'subQueryWebhooks',
        ];
        foreach ($subQueries as $name) {
            Database::addFilter(
                $name,
                fn () => null,
                fn () => []
            );
        }

        $dbForPlatform->setValidation(false);
        $dbForPlatform->purgeCachedCollection('projects');

        $relocation = new Relocation(
            $dbForPlatform,
            new Handles($pools, $cache, $authorization),
            new Bootstrap(Config::getParam('collections', [])['projects'] ?? []),
            $executionStore,
        );

        $resolve = static fn (Document $project): Database => Relocation::dedicated($project)
            ? $relocation->source($project)
            : $getProjectDB($project);

        $count = 0;
        try {
            $total = $dbForPlatform->count('projects') + 1;
        } catch (\Throwable) {
            $total = 0;
        }

        /** @var array<string, list<string>> $failures project id => what stopped its relocation */
        $failures = [];

        foreach ($dbForPlatform->cursor('projects', batchSize: 25) as $project) {
            $this->upgrade($migration, $project, $resolve($project), $dbForPlatform, $authorization, $resolve, $register);

            try {
                $relocation->move($project);
            } catch (\Throwable $error) {
                $failures[$project->getId()] = $error instanceof Unverified ? $error->issues : [$error->getMessage()];
                Console::error('Failed to relocate project "' . $project->getId() . '" onto the shared tables');
            }

            Console::log('Migrated ' . ++$count . '/' . $total . ' projects...');
        }

        $this->upgrade($migration, $console, $getProjectDB($console), $dbForPlatform, $authorization, $getProjectDB, $register);

        if ($failures !== []) {
            foreach ($failures as $projectId => $issues) {
                Console::error("Project {$projectId} did not finish relocating:");

                foreach ($issues as $issue) {
                    Console::error("  - {$issue}");
                }
            }

            Console::error('Relocation failed for ' . \count($failures) . ' project(s): ' . \implode(', ', \array_keys($failures)) . '. Resolve the issues above and run migrate again: a project not yet flipped is copied again from its untouched dedicated tables, and a flipped one finishes dropping them.');
            Console::exit(1);
            return;
        }

        Console::success('Migration completed');
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @throws \Throwable
     */
    private function upgrade(
        Migration $migration,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        Authorization $authorization,
        callable $getProjectDB,
        Registry $register,
    ): void {
        $dbForProject->setValidation(false);

        try {
            $migration->setProject($project, $dbForProject, $dbForPlatform, $authorization, $getProjectDB);

            $pdo = $register->get('db', true);
            if ($pdo instanceof PDO) {
                $migration->setPDO($pdo);
            }

            $migration->execute();
        } catch (\Throwable $error) {
            Console::error('Failed to migrate project "' . $project->getId() . '" with error: ' . $error->getMessage());
            throw $error;
        }
    }
}

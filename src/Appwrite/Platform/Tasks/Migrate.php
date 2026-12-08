<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Migration\Migration;
use Redis;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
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
            ->callback($this->action(...));
    }

    /**
     * @param string $version
     * @param Database $dbForPlatform
     * @param callable(Document): Database $getProjectDB
     * @param Registry $register
     * @return void
     * @throws Exception
     */
    public function action(
        string $version,
        Database $dbForPlatform,
        callable $getProjectDB,
        Registry $register,
        Authorization $authorization,
        Document $console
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
        $migration->setPools($register->get('pools'));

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

        $count = 0;
        try {
            $total = $dbForPlatform->count('projects') + 1;
        } catch (\Throwable) {
            $total = 0;
        }

        foreach ($dbForPlatform->cursor('projects', batchSize: 25) as $project) {
            /** @var Database $dbForProject */
            $dbForProject = $getProjectDB($project);
            $dbForProject->setValidation(false);

            try {
                $migration
                    ->setProject($project, $dbForProject, $dbForPlatform, $authorization, $getProjectDB);

                $db = $register->get('db', true);
                if ($db instanceof \Utopia\Database\PDO) {
                    $migration->setPDO($db);
                }

                $migration->execute();
            } catch (\Throwable $th) {
                Console::error('Failed to migrate project "' . $project->getId() . '" with error: ' . $th->getMessage());
                throw $th;
            }

            Console::log('Migrated ' . ++$count . '/' . $total . ' projects...');
        }

        try {
            $migration
                ->setProject($console, $getProjectDB($console), $dbForPlatform, $authorization, $getProjectDB);

            $db = $register->get('db', true);
            if ($db instanceof \Utopia\Database\PDO) {
                $migration->setPDO($db);
            }

            $migration->execute();
        } catch (\Throwable $th) {
            Console::error('Failed to migrate project "console" with error: ' . $th->getMessage());
            throw $th;
        }

        Console::success('Migration completed');
    }
}

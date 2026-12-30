<?php

// Rust signs each filter by the lines of its closures (crates/appwrite/core/src/database/filters.rs): keep them in place
use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Project\Cipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Network\Platform;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Platform\Modules\Videos\Base as Videos;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\Schema\ColumnType;

Database::addFilter(
    'casting',
    function (mixed $value) {
        return json_encode(['value' => $value], JSON_PRESERVE_ZERO_FRACTION);
    },
    function (mixed $value) {
        if (is_null($value)) {
            return;
        }

        return json_decode($value, true)['value'];
    }
);

Database::addFilter(
    'enum',
    function (mixed $value, Document $attribute) {
        if ($attribute->isSet('elements')) {
            $attribute->removeAttribute('elements');
        }

        return $value;
    },
    function (mixed $value, Document $attribute) {
        $formatOptions = $attribute->getAttribute('formatOptions', []);
        if (\is_string($formatOptions)) {
            $formatOptions = \json_decode($formatOptions, true) ?? [];
        }
        if (\is_array($formatOptions) && isset($formatOptions['elements'])) {
            $attribute->setAttribute('elements', $formatOptions['elements']);
        }

        return $value;
    }
);

Database::addFilter(
    'range',
    function (mixed $value, Document $attribute) {
        if ($attribute->isSet('min')) {
            $attribute->removeAttribute('min');
        }
        if ($attribute->isSet('max')) {
            $attribute->removeAttribute('max');
        }

        return $value;
    },
    function (mixed $value, Document $attribute) {
        $formatOptions = $attribute->getAttribute('formatOptions', []);
        if (\is_string($formatOptions)) {
            $formatOptions = \json_decode($formatOptions, true) ?? [];
        }
        if (\is_array($formatOptions) && (isset($formatOptions['min']) || isset($formatOptions['max']))) {
            $attribute
                ->setAttribute('min', $formatOptions['min'])
                ->setAttribute('max', $formatOptions['max']);
        }

        return $value;
    }
);

Database::addFilter(
    'subQueryAttributes',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        $attributes = $database->getAuthorization()->skip(fn () => $database->find('attributes', [
            Query::equal('collectionInternalId', [$document->getSequence()]),
            Query::equal('databaseInternalId', [$document->getAttribute('databaseInternalId')]),
            Query::limit($database->getLimitForAttributes() ?: APP_LIMIT_SUBQUERY),
        ]));

        foreach ($attributes as $attribute) {
            $attributeType = $attribute->getAttribute('type');

            switch ($attributeType) {
                case ColumnType::Relationship->value:
                    $options = $attribute->getAttribute('options');
                    foreach ($options as $key => $value) {
                        $attribute->setAttribute($key, $value);
                    }
                    break;

                case ColumnType::String->value:
                case ColumnType::Varchar->value:
                case ColumnType::Text->value:
                case ColumnType::MediumText->value:
                case ColumnType::LongText->value:
                    $filters = $attribute->getAttribute('filters', []);
                    $attribute->setAttribute('encrypt', in_array('encrypt', $filters));
                    break;
            }
        }

        return $attributes;
    }
);

Database::addFilter(
    'subQueryIndexes',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('indexes', [
                Query::equal('collectionInternalId', [$document->getSequence()]),
                Query::equal('databaseInternalId', [$document->getAttribute('databaseInternalId')]),
                Query::limit($database->getLimitForIndexes()),
            ]));
    }
);

Database::addFilter(
    'subQueryPlatforms',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        $platforms = $database->getAuthorization()->skip(fn () => $database
            ->find('platforms', [
                Query::equal('projectInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));

        foreach ($platforms as $platform) {
            $platform->setAttribute('type', Platform::mapDeprecatedType($platform->getAttribute('type')));
        }

        return $platforms;
    }
);

Database::addFilter(
    'subQueryKeys',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('keys', [
                Query::equal('resourceType', ['projects']),
                Query::equal('resourceInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryRuleRecords',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('ruleRecords', [
                Query::equal('ruleInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

// Dev keys were removed in 2.3.0, but installs that have not yet run the V25
// migration still carry this filter on the projects collection. Without it
// registered, every project document fails to decode.
Database::addFilter(
    'subQueryDevKeys',
    function (mixed $value) {
        return;
    },
    function (mixed $value) {
        return [];
    }
);

Database::addFilter(
    'subQueryWebhooks',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('webhooks', [
                Query::equal('projectInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQuerySessions',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database->find('sessions', [
            Query::equal('userInternalId', [$document->getSequence()]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));
    }
);

Database::addFilter(
    'subQueryDeviceSessions',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database->find('sessions', [
            Query::equal('deviceInternalId', [$document->getSequence()]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));
    }
);

Database::addFilter(
    'subQueryTokens',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database
            ->find('tokens', [
                Query::equal('userInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryChallenges',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database
            ->find('challenges', [
                Query::equal('userInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryAuthenticators',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('authenticators', [
                Query::equal('userInternalId', [$document->getSequence()]),
                Query::orderDesc('$createdAt'),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryMemberships',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database
            ->find('memberships', [
                Query::equal('userInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryVariables',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        $resourceType = match ($document->getCollection()) {
            'functions' => ['function'],
            'sites' => ['site'],
            default => [],
        };

        return empty($resourceType) ? [] : $database->getAuthorization()->skip(fn () => $database
            ->find('variables', [
                Query::equal('resourceInternalId', [$document->getSequence()]),
                Query::equal('resourceType', $resourceType),
                Query::orderAsc('resourceType'),
                Query::orderAsc(),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'encrypt',
    // Encrypts with the key of the project that owns the row. A value whose project cannot be found is never written
    function (mixed $value, Document $document, Database $database, string $attribute, string $collection) {
        // A project's row has no key to bind to while it is created, nor at version 0, until `migrate` gives it one: its empty
        // values, such as smtp's default, are stored as they are. Any other value is encrypted, an empty one too
        if (\in_array($value, ['', '[]', '{}'], true) && \Appwrite\Encryption\Project\Owner::isUnkeyedProjectRow($collection, $document) && !\Appwrite\Encryption\Project\Owner::isDedicated($database)) {
            return $value;
        }

        // A dedicated database keeps the server key
        if (\Appwrite\Encryption\Project\Owner::isDedicated($database)) {
            $version = EncryptionKey::version();
            $key = EncryptionKey::get($version);
            if ($key === '') {
                throw new \RuntimeException('_APP_OPENSSL_KEY_V' . $version . ' is not configured, refusing to encrypt.');
            }
            $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
            $tag = null;
            $data = OpenSSL::encrypt($value, OpenSSL::CIPHER_AES_128_GCM, $key, 0, $iv, $tag);

            return \json_encode(['data' => $data, 'method' => OpenSSL::CIPHER_AES_128_GCM, 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag ?? ''), 'version' => $version], JSON_UNESCAPED_SLASHES);
        }

        // One platform handle per caller handle, never one per value
        static $platforms = new \WeakMap();
        if (!isset($platforms[$database])) {
            $register = $GLOBALS['register'] ?? throw new \RuntimeException('Registry not initialized');
            $platform = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization())->platform();
            // False: a platform row reads its key and owner on the caller's handle, which may hold the pool's only connection
            $platforms[$database] = \Appwrite\Encryption\Project\Owner::isPlatform($platform, $database) ? false : $platform;
        }
        $platform = $platforms[$database] ?: $database;
        // The library's collection, not the document's: a bulk update's one document names none and stands for every row. On the
        // platform that tells the owner of a table that is all the console's; one whose rows name their project is refused
        $project = \Appwrite\Encryption\Project\Owner::getProject($platform, $database, $collection, $document);
        $projectKeys = new Keys($platform, new Env());

        return (new Cipher($projectKeys))->encrypt((string) $value, $project, $projectKeys->current($project, $database, $collection, $document));
    },
    function (mixed $value, Document $document, Database $database, string $attribute, string $collection) {
        if (is_null($value) || \Appwrite\Encryption\Plaintext::accepts($collection, $attribute, (string) $value)) {
            return $value;
        }

        // Only a project's row may hold an empty value as it is (see encode): anywhere else it is not encrypted, and fails
        if (\in_array($value, ['', '[]', '{}'], true) && \Appwrite\Encryption\Project\Owner::isProjectRow($collection, $document) && !\Appwrite\Encryption\Project\Owner::isDedicated($database)) {
            return $value;
        }

        $value = json_decode($value, true);

        // A value naming a project key opens only with that key, never with the server key. Its keys are read as encode reads them
        if (\is_array($value) && \array_key_exists('key', $value)) {
            // One platform handle per caller handle, never one per value
            static $platforms = new \WeakMap();
            if (!isset($platforms[$database])) {
                $register = $GLOBALS['register'] ?? throw new \RuntimeException('Registry not initialized');
                $platform = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization())->platform();
                // False: a platform row reads on the caller's handle, which may hold the pool's only connection
                $platforms[$database] = \Appwrite\Encryption\Project\Owner::isPlatform($platform, $database) ? false : $platform;
            }
            $platform = $platforms[$database] ?: $database;
            return (new Cipher(new Keys($platform, new Env())))->decrypt($value, \Appwrite\Encryption\Project\Owner::getProject($platform, $database, $collection, $document), $collection, $attribute);
        }

        $key = EncryptionKey::get((string) $value['version']);

        return OpenSSL::decrypt($value['data'], $value['method'], $key, 0, hex2bin($value['iv']), hex2bin($value['tag']));
    }
);

Database::addFilter(
    'subQueryProjectVariables',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('variables', [
                Query::equal('resourceType', ['project']),
                Query::limit(APP_LIMIT_SUBQUERY)
            ]));
    }
);

Database::addFilter(
    'userSearch',
    function (mixed $value, Document $user) {
        $searchValues = [
            $user->getId(),
            $user->getAttribute('email', ''),
            $user->getAttribute('name', ''),
            $user->getAttribute('phone', '')
        ];

        foreach ($user->getAttribute('labels', []) as $label) {
            $searchValues[] = 'label:' . $label;
        }

        $search = implode(' ', \array_filter($searchValues));

        return $search;
    },
    function (mixed $value) {
        return $value;
    }
);

Database::addFilter(
    'subQueryTargets',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return  $database->getAuthorization()->skip(fn () => $database
            ->find('targets', [
                Query::equal('userInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY)
            ]));
    }
);

Database::addFilter(
    'subQueryTopicTargets',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        $subscribers = $database->getAuthorization()->skip(fn () => $database->find('subscribers', [
            Query::select(['targetInternalId']),
            Query::equal('topicInternalId', [$document->getSequence()]),
            Query::limit(APP_LIMIT_SUBSCRIBERS_SUBQUERY)
        ]));

        $targetIds = \array_map(
            fn (Document $subscriber) => $subscriber->getAttribute('targetInternalId'),
            $subscribers
        );

        if (\count($targetIds) === 0) {
            return [];
        }

        return $database->skipValidation(fn () => $database->find('targets', [
            Query::equal('$sequence', $targetIds),
            Query::limit(\count($targetIds))
        ]));
    }
);

Database::addFilter(
    'providerSearch',
    function (mixed $value, Document $provider) {
        $searchValues = [
            $provider->getId(),
            $provider->getAttribute('name', ''),
            $provider->getAttribute('provider', ''),
            $provider->getAttribute('type', '')
        ];

        $search = \implode(' ', \array_filter($searchValues));

        return $search;
    },
    function (mixed $value) {
        return $value;
    }
);

Database::addFilter(
    'topicSearch',
    function (mixed $value, Document $topic) {
        $searchValues = [
            $topic->getId(),
            $topic->getAttribute('name', ''),
            $topic->getAttribute('description', ''),
        ];

        $search = \implode(' ', \array_filter($searchValues));

        return $search;
    },
    function (mixed $value) {
        return $value;
    }
);

Database::addFilter(
    'messageSearch',
    function (mixed $value, Document $message) {
        $searchValues = [
            $message->getId(),
            $message->getAttribute('description', ''),
            $message->getAttribute('status', ''),
        ];

        $data = \json_decode($message->getAttribute('data', []), true);
        $providerType = $message->getAttribute('providerType', '');

        switch ($providerType) {
            case MESSAGE_TYPE_EMAIL:
                $searchValues[] = $data['subject'];
                $searchValues[] = MESSAGE_TYPE_EMAIL;
                break;
            case MESSAGE_TYPE_SMS:
                $searchValues[] = $data['content'];
                $searchValues[] = MESSAGE_TYPE_SMS;
                break;
            case MESSAGE_TYPE_PUSH:
                $searchValues[] = $data['title'] ?? '';
                $searchValues[] = MESSAGE_TYPE_PUSH;
                break;
        }

        $search = \implode(' ', \array_filter($searchValues));

        return $search;
    },
    function (mixed $value) {
        return $value;
    }
);


Database::addFilter(
    'subQueryOrganizationKeys',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('keys', [
                Query::equal('resourceType', ['teams']),
                Query::equal('resourceInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryAccountKeys',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database
            ->find('keys', [
                Query::equal('resourceType', ['users']),
                Query::equal('resourceInternalId', [$document->getSequence()]),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]));
    }
);

Database::addFilter(
    'subQueryRenditions',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        // Same find as the master manifest, for every output a manifest can request. The column is
        // per video, so the caller keeps the renditions for its own output. Skip the video
        // subqueries so decoding a rendition does not load its segments.
        return $database->getAuthorization()->skip(fn () => $database->skipFilters(
            fn () => $database->find('videosRenditions', [
                Query::equal('videoInternalId', [$document->getSequence()]),
                Query::equal('output', Videos::OUTPUTS),
                Query::equal('status', [Videos::STATUS_READY]),
                // Lowest resolution first so a player can open on the cheapest rung.
                Query::orderAsc('height'),
                Query::orderAsc('width'),
                Query::orderAsc('videoBitRate'),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]),
            APP_VIDEOS_SUBQUERIES,
        ));
    }
);

Database::addFilter(
    'subQueryCaptions',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        // Skip the video subqueries so decoding a caption does not load its segments.
        return $database->getAuthorization()->skip(fn () => $database->skipFilters(
            fn () => $database->find('videosCaptions', [
                Query::equal('videoInternalId', [$document->getSequence()]),
                Query::orderAsc(),
                Query::limit(APP_LIMIT_SUBQUERY),
            ]),
            APP_VIDEOS_SUBQUERIES,
        ));
    }
);

Database::addFilter(
    'subQueryRenditionSegments',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database->find('videosRenditionsSegments', [
            Query::equal('renditionInternalId', [$document->getSequence()]),
            Query::orderAsc('$sequence'),
            Query::limit(PHP_INT_MAX),
        ]));
    }
);

Database::addFilter(
    'subQueryCaptionSegments',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database->find('videosCaptionsSegments', [
            Query::equal('captionInternalId', [$document->getSequence()]),
            Query::orderAsc('$sequence'),
            Query::limit(PHP_INT_MAX),
        ]));
    }
);

Database::addFilter(
    'subQueryReportInsights',
    function (mixed $value) {
        return;
    },
    function (mixed $value, Document $document, Database $database) {
        return $database->getAuthorization()->skip(fn () => $database->find('insights', [
            Query::equal('projectInternalId', [$document->getAttribute('projectInternalId')]),
            Query::equal('reportInternalId', [$document->getSequence()]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));
    }
);

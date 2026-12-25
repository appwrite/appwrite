<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Reviews;

use Tests\E2E\Client;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;

trait ReviewsBase
{
    private function reviewHeaders(): array
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        return $this->rustHeaders($headers);
    }

    private function rustHeaders(array $headers): array
    {
        // Finish project setup before directing requests to Rust without PHP fallback.
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $this->client->setEndpoint($rust);
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
            $headers['x-appwrite-fallback'] = '1';
        }

        return $headers;
    }

    public function testListReviewsRequiresAccess(): void
    {
        $headers = $this->reviewHeaders();
        unset($headers['cookie'], $headers['x-appwrite-mode']);

        $response = $this->client->call(Client::METHOD_GET, '/reviews', $headers);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

    public function testGetReviewMissing(): void
    {
        $headers = $this->reviewHeaders();

        $missing = $this->client->call(Client::METHOD_GET, '/reviews/' . \uniqid('missing'), $headers);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('review_not_found', $missing['body']['type']);

        $invalid = $this->client->call(Client::METHOD_GET, '/reviews/-invalid', $headers);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);
    }

    public function testUpdateReviewResourcesMissing(): void
    {
        $headers = $this->reviewHeaders();
        $missing = \uniqid('missing');

        foreach ([
            [Client::METHOD_PATCH, '/reviews/repositories/' . $missing . '/strength', ['strength' => 'expert'], 'repository_not_found'],
            [Client::METHOD_DELETE, '/reviews/repositories/' . $missing, [], 'repository_not_found'],
            [Client::METHOD_PATCH, '/reviews/installations/' . $missing, ['newRepositories' => true], 'installation_not_found'],
            [Client::METHOD_DELETE, '/reviews/learnings/' . $missing, [], 'review_learning_not_found'],
        ] as [$method, $path, $params, $type]) {
            $response = $this->client->call($method, $path, $headers, $params);
            $this->assertSame(404, $response['headers']['status-code'], $path);
            $this->assertSame($type, $response['body']['type'], $path);
        }

        $invalid = $this->client->call(Client::METHOD_PATCH, '/reviews/repositories/' . $missing . '/strength', $headers, [
            'strength' => 'unknown',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);
    }

    public function testGetReviewNamedRoutes(): void
    {
        $headers = $this->reviewHeaders();

        // A named endpoint must not be interpreted as a review ID.
        foreach (['authors', 'categories', 'summary'] as $name) {
            $response = $this->client->call(Client::METHOD_GET, '/reviews/' . $name, $headers, ['range' => 'invalid']);
            $this->assertSame(400, $response['headers']['status-code'], $name);
            $this->assertSame('general_argument_invalid', $response['body']['type'], $name);
        }
    }

    public function testGetReviewSummary(): void
    {
        $headers = $this->reviewHeaders();
        $missing = \uniqid('missing');
        foreach (['' => 30, '7d' => 7, '30d' => 30, '90d' => 90] as $range => $days) {
            $params = ['repositoryId' => $missing];
            if ($range !== '') {
                $params['range'] = $range;
            }
            $response = $this->client->call(Client::METHOD_GET, '/reviews/summary', $headers, $params);
            $this->assertSame(200, $response['headers']['status-code']);
            $summary = $response['body'];
            $this->assertCount(2, $summary['periods']);
            [$current, $previous] = $summary['periods'];
            $this->assertSame($current['start'], $previous['end']);
            $this->assertSame(0, $current['duration']);
            $this->assertSame(0, $previous['reviews']);
            // Anchor to the response clock so a request spanning midnight still checks whole UTC days.
            $today = (new \DateTimeImmutable($current['end']))->setTimezone(new \DateTimeZone('UTC'))->setTime(0, 0);
            $start = $today->modify('-' . ($days - 1) . ' days');
            $format = 'Y-m-d\TH:i:s.vP';
            $this->assertSame($start->format($format), $current['start']);
            $this->assertSame($start->modify("-{$days} days")->format($format), $previous['start']);
            $this->assertCount($days, $summary['days']);
            foreach ($summary['days'] as $offset => $day) {
                $this->assertSame($start->modify("+{$offset} days")->format($format), $day['date']);
            }
            $this->assertSame(0, array_sum(array_column($summary['days'], 'reviews')));
            $this->assertSame([], $summary['repositories']);
        }
    }

    public function testListReviewAuthors(): void
    {
        $headers = $this->reviewHeaders();
        $missing = \uniqid('missing');
        foreach ([null, '7d', '30d', '90d'] as $range) {
            $params = ['repositoryId' => $missing];
            if ($range !== null) {
                $params['range'] = $range;
            }
            $response = $this->client->call(Client::METHOD_GET, '/reviews/authors', $headers, $params);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(0, $response['body']['total']);
            $this->assertSame([], $response['body']['authors']);
        }
    }

    public function testListReviewCategories(): void
    {
        $headers = $this->reviewHeaders();
        $missing = \uniqid('missing');
        foreach ([null, '7d', '30d', '90d'] as $range) {
            $params = ['repositoryId' => $missing];
            if ($range !== null) {
                $params['range'] = $range;
            }
            $response = $this->client->call(Client::METHOD_GET, '/reviews/categories', $headers, $params);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(0, $response['body']['total']);
            $this->assertSame([], $response['body']['categories']);
        }
    }

    public function testListReviewRepositoriesAndLearnings(): void
    {
        $headers = $this->reviewHeaders();
        $missing = \uniqid('missing');
        foreach (['repositories' => 'installationId', 'learnings' => 'author'] as $name => $filter) {
            $path = '/reviews/' . $name;
            $page = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::equal($filter, [$missing])->toString()],
            ]);
            $this->assertSame(200, $page['headers']['status-code'], $name);
            $this->assertSame([], $page['body'][$name]);
            $this->assertSame(0, $page['body']['total']);

            $cursor = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::cursorAfter(new Document(['$id' => $missing]))->toString()],
            ]);
            $this->assertSame(400, $cursor['headers']['status-code'], $name);
            $this->assertSame('general_cursor_not_found', $cursor['body']['type']);

            $invalid = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::equal('projectInternalId', [$missing])->toString()],
            ]);
            $this->assertSame(400, $invalid['headers']['status-code'], $name);
            $this->assertSame('general_argument_invalid', $invalid['body']['type']);
        }
    }

    public function testListReviewEventsMissingReview(): void
    {
        $path = '/reviews/' . \uniqid('missing') . '/events';
        $headers = $this->reviewHeaders();
        $missing = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('review_not_found', $missing['body']['type']);

        $invalid = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::equal('reviewInternalId', ['invalid'])->toString()],
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);
    }

    public function testListReviews(): void
    {
        $headers = $this->reviewHeaders();

        // These reads do not need an installed provider or a running review service.
        $missing = \uniqid('missing');
        foreach ([true, false] as $includeTotal) {
            $page = $this->client->call(Client::METHOD_GET, '/reviews', $headers, [
                'queries' => [
                    Query::equal('repositoryId', [$missing])->toString(),
                    Query::orderDesc('$createdAt')->toString(),
                    Query::limit(1)->toString(),
                ],
                'total' => $includeTotal,
            ]);
            $this->assertSame(200, $page['headers']['status-code']);
            $this->assertSame(0, $page['body']['total']);
            $this->assertSame([], $page['body']['reviews']);
        }

        $cursor = $this->client->call(Client::METHOD_GET, '/reviews', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $missing]))->toString()],
        ]);
        $this->assertSame(400, $cursor['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $cursor['body']['type']);

        $invalid = $this->client->call(Client::METHOD_GET, '/reviews', $headers, [
            'queries' => [Query::equal('repositoryInternalId', [$missing])->toString()],
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);
    }
}

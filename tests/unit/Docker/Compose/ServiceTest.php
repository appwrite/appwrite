<?php

declare(strict_types=1);

namespace Tests\Unit\Docker\Compose;

use Appwrite\Docker\Compose\Service;
use PHPUnit\Framework\TestCase;

final class ServiceTest extends TestCase
{
    public function testPortsKeepHostBinding(): void
    {
        $service = new Service([
            'ports' => [
                '127.0.0.1:8080:80',
                '[::1]:8443:443',
                '2080:80',
                '${_APP_HTTP_PORT:-80}:80',
                9000,
            ],
        ]);

        $this->assertSame([
            '127.0.0.1:8080' => '80',
            '[::1]:8443' => '443',
            '2080' => '80',
            '${_APP_HTTP_PORT:-80}' => '80',
            '9000' => '',
        ], $service->getPorts());
    }

    public function testLabelsFromTheListForm(): void
    {
        $service = new Service([
            'labels' => [
                'traefik.enable=true',
                'traefik.http.routers.api.rule=Host(`a`) || Host(`b`)',
                'traefik.http.middlewares.api.headers.customrequestheaders.X-Empty=',
            ],
        ]);

        $this->assertSame([
            'traefik.enable' => 'true',
            'traefik.http.routers.api.rule' => 'Host(`a`) || Host(`b`)',
            'traefik.http.middlewares.api.headers.customrequestheaders.X-Empty' => '',
        ], $service->getLabels());
    }

    public function testLabelsFromTheMapForm(): void
    {
        $service = new Service([
            'labels' => [
                'traefik.enable' => true,
                'traefik.http.routers.api.priority' => 10,
            ],
        ]);

        $this->assertSame([
            'traefik.enable' => 'true',
            'traefik.http.routers.api.priority' => '10',
        ], $service->getLabels());
    }

    public function testLabelsWhenMissing(): void
    {
        $this->assertSame([], (new Service([]))->getLabels());
    }
}

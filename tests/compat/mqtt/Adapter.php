<?php

namespace Tests\Compat\Mqtt;

use Utopia\Mqtt\Packet;
use Utopia\Mqtt\Packet\Connect;
use Utopia\Mqtt\Packet\Puback;
use Utopia\Mqtt\Packet\Publish;
use Utopia\Mqtt\Packet\Specs\V3;
use Utopia\Mqtt\Packet\Specs\V5;
use Utopia\Mqtt\Properties;
use Utopia\Mqtt\Subscription\Store;

final class Adapter implements \Tests\Compat\Adapter, \Tests\Compat\Benchmarks
{
    public function operations(): array
    {
        return [];
    }

    public function benchmarks(): array
    {
        $hex = json_decode(file_get_contents(__DIR__ . '/fixtures.json'), true, flags: JSON_THROW_ON_ERROR);
        $fixtures = array_map('hex2bin', $hex);
        $cases = [];
        foreach (['build3', 'build5', 'batch', 'connect', 'publish', 'ack', 'mixed', 'refused', 'frames', 'fanout', 'loopback'] as $name) {
            $cases[$name] = [$name, static fn () => self::setup($name, $fixtures)];
        }
        return $cases;
    }

    private static function setup(string $name, array $fixtures): callable
    {
        $msg = $fixtures['publish5'];
        $publish = static fn () => V5::publish('a/b', "\0hi", 1, 9, null, true);
        $ack = static fn ($bytes) => Puback::decode(Packet::parse($bytes)->body);
        if ($publish() !== $msg) {
            throw new \LogicException('Unexpected PUBLISH bytes');
        }
        switch ($name) {
            case 'build3':
                $call = static fn () => V3::publish('a/b', "\0hi", 1, 9, true);
                $ok = $call() === $fixtures['publish3'];
                break;
            case 'build5':
                return $publish;
            case 'batch':
                $names = array_map(static fn ($n) => "a/$n", range(0, 49));
                $call = static fn () => V5::subscribe(7, $names, 1);
                $ok = $call() === $fixtures['batch'];
                break;
            case 'connect':
                $bytes = $fixtures['connect5'];
                $call = static fn () => Connect::decode(Packet::parse($bytes)->body);
                $c = $call();
                $ok = $c->clientId === 'cid' && $c->authData === "\0\xff" && $c->userProperties()['k'] === 'b';
                break;
            case 'publish':
                $call = static fn () => Publish::decode(Packet::parse($msg), 5);
                $p = $call();
                $ok = $p->topic === 'a/b' && $p->payload === "\0hi" && $p->packetId === 9;
                break;
            case 'ack':
            case 'refused':
                $bytes = $fixtures[$name === 'ack' ? 'puback5' : 'refused'];
                $call = static fn () => $ack($bytes);
                $a = $call();
                $ok = $a->packetId === 9 && $a->reasonCode === ($name === 'ack' ? 0 : 135);
                break;
            case 'mixed':
                $bytes = $fixtures['suback5'];
                $call = static function () use ($bytes) {
                    $body = Packet::parse($bytes)->body;
                    [$id, $pos] = Packet::readInt16($body, 0);
                    return [$id, substr($body, Properties::skip($body, $pos))];
                };
                $ok = $call() === [7, "\x01\x87"];
                break;
            case 'frames':
                $tail = substr($msg, 0, 3);
                $bytes = str_repeat($msg, 50) . $tail;
                $call = static fn () => Packet::frames($bytes);
                $ok = $call() === [array_fill(0, 50, $msg), $tail];
                break;
            case 'fanout':
                $store = new Store();
                for ($fd = 1; $fd <= 50; $fd++) {
                    $store->subscribe('p', 'u', 'a/+', $fd, 0);
                    $store->subscribe('p', 'u', 'a/#', $fd, 1);
                }
                $call = static fn () => $store->getSubscribers('p', 'a/b');
                $ok = $call() === array_fill(1, 50, 1);
                break;
            case 'loopback':
                $stream = stream_socket_client('tcp://127.0.0.1:18997', timeout: 3);
                stream_set_timeout($stream, 3);
                $call = static function () use ($stream, $publish, $ack) {
                    $data = $publish();
                    if (fwrite($stream, $data) !== strlen($data)) {
                        throw new \RuntimeException('Short local write');
                    }
                    return $ack(stream_get_contents($stream, 4));
                };
                $a = $call();
                $ok = $a->packetId === 9 && $a->reasonCode === 0;
                break;
            default:
                throw new \LogicException('Unknown MQTT case');
        }
        if (!$ok) {
            throw new \LogicException("Unexpected MQTT result for $name");
        }
        return $call;
    }
}

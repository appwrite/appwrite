<?php

namespace Utopia\Migration\Tests\Sources\Analytics;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Migration\Resource;
use Utopia\Migration\Sources\Analytics\Mapping;

final class MappingTest extends TestCase
{
    /**
     * @return iterable<string, array{string, string, string}>
     */
    public static function values(): iterable
    {
        yield 'mobile device' => [Resource::TYPE_ANALYTICS_DEVICES, 'Mobile', 'smartphone'];
        yield 'laptop device' => [Resource::TYPE_ANALYTICS_DEVICES, 'Laptop', 'desktop'];
        yield 'other device' => [Resource::TYPE_ANALYTICS_DEVICES, 'Tablet', 'tablet'];
        yield 'direct source' => [Resource::TYPE_ANALYTICS_SOURCES, 'Direct / None', ''];
        yield 'known source' => [Resource::TYPE_ANALYTICS_SOURCES, 'Google', 'google.com'];
        yield 'twitter source' => [Resource::TYPE_ANALYTICS_SOURCES, 'Twitter', 't.co'];
        yield 'x source' => [Resource::TYPE_ANALYTICS_SOURCES, 'X', 't.co'];
        yield 'x (twitter) source' => [Resource::TYPE_ANALYTICS_SOURCES, 'X (Twitter)', 't.co'];
        yield 'hacker news source' => [Resource::TYPE_ANALYTICS_SOURCES, 'Hacker News', 'news.ycombinator.com'];
        yield 'chatgpt source' => [Resource::TYPE_ANALYTICS_SOURCES, 'ChatGPT', 'chatgpt.com'];
        yield 'gmail source' => [Resource::TYPE_ANALYTICS_SOURCES, 'Gmail', 'mail.google.com'];
        yield 'unknown source' => [Resource::TYPE_ANALYTICS_SOURCES, 'News.YCombinator.com', 'news.ycombinator.com'];
        yield 'country' => [Resource::TYPE_ANALYTICS_COUNTRIES, 'EE', 'EE'];
        yield 'page' => [Resource::TYPE_ANALYTICS_PAGES, '/Blog', '/Blog'];
        yield 'utm source' => [Resource::TYPE_ANALYTICS_UTM_SOURCES, 'Google', 'Google'];
        yield 'unset utm source' => [Resource::TYPE_ANALYTICS_UTM_SOURCES, '(not set)', ''];
        yield 'unset browser' => [Resource::TYPE_ANALYTICS_BROWSERS, '(not set)', ''];
        yield 'unset device' => [Resource::TYPE_ANALYTICS_DEVICES, '(not set)', ''];
        yield 'utm content' => [Resource::TYPE_ANALYTICS_UTM_CONTENTS, 'Hero_Button', 'Hero_Button'];
        yield 'unset utm content' => [Resource::TYPE_ANALYTICS_UTM_CONTENTS, '(not set)', ''];
        yield 'utm term' => [Resource::TYPE_ANALYTICS_UTM_TERMS, 'Open Source', 'Open Source'];
        yield 'unset utm term' => [Resource::TYPE_ANALYTICS_UTM_TERMS, '(not set)', ''];
        yield 'hostname' => [Resource::TYPE_ANALYTICS_HOSTNAMES, 'docs.example.com', 'docs.example.com'];
        yield 'unset hostname' => [Resource::TYPE_ANALYTICS_HOSTNAMES, '(none)', ''];

        foreach ([
            'Direct' => 'direct',
            'Organic Search' => 'search',
            'AI Assistants' => 'ai',
            'Organic Social' => 'social',
            'Organic Video' => 'social',
            'Email' => 'email',
            'Cross-network' => 'paid',
            'Display' => 'paid',
            'Paid Other' => 'paid',
            'Paid Search' => 'paid',
            'Paid Shopping' => 'paid',
            'Paid Social' => 'paid',
            'Paid Video' => 'paid',
            'Affiliates' => 'referral',
            'Organic Shopping' => 'referral',
            'Referral' => 'referral',
            'Audio' => 'direct',
            'Mobile Push Notifications' => 'direct',
            'SMS' => 'direct',
        ] as $channel => $expected) {
            yield $channel.' channel' => [Resource::TYPE_ANALYTICS_CHANNELS, $channel, $expected];
        }
    }

    #[DataProvider('values')]
    public function testMap(string $type, string $value, string $expected): void
    {
        $this->assertSame($expected, (new Mapping())->map($type, $value));
    }
}

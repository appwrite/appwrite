<?php

namespace Utopia\Migration\Sources\Analytics;

use Utopia\Migration\Resource;

/**
 * Maps provider values onto the values live analytics stores, so imported and
 * live rows for the same thing land on one breakdown row.
 */
class Mapping
{
    /**
     * Live stores DeviceDetector types, which have no laptop.
     */
    protected const DEVICES = [
        'mobile' => 'smartphone',
        'laptop' => 'desktop',
    ];

    /**
     * Provider display names to the referrer host live stores (without `www.`).
     * Approximate: an imported source missing here stays its own row.
     */
    protected const SOURCES = [
        'direct / none' => '',
        '(direct)' => '',
        '(none)' => '',
        'google' => 'google.com',
        'bing' => 'bing.com',
        'duckduckgo' => 'duckduckgo.com',
        'facebook' => 'facebook.com',
        'hacker news' => 'news.ycombinator.com',
        // Twitter and X links refer through their shortener
        'twitter' => 't.co',
        'x' => 't.co',
        'x (twitter)' => 't.co',
        'linkedin' => 'linkedin.com',
        'reddit' => 'reddit.com',
        'github' => 'github.com',
        'youtube' => 'youtube.com',
        'chatgpt' => 'chatgpt.com',
        'gmail' => 'mail.google.com',
    ];

    /**
     * Provider channels to the closest of live's seven.
     */
    protected const CHANNELS = [
        'organic search' => 'search',
        'ai assistants' => 'ai',
        'organic social' => 'social',
        'organic video' => 'social',
        'cross-network' => 'paid',
        'display' => 'paid',
        'paid other' => 'paid',
        'paid search' => 'paid',
        'paid shopping' => 'paid',
        'paid social' => 'paid',
        'paid video' => 'paid',
        'affiliates' => 'referral',
        'organic shopping' => 'referral',
        // Live reads these mediums as untagged, and they rarely carry a referrer
        'audio' => 'direct',
        'mobile push notifications' => 'direct',
        'sms' => 'direct',
    ];

    public function map(string $type, string $value): string
    {
        // Live stores an unset value as ''
        if ($value === '(not set)') {
            return '';
        }

        return match ($type) {
            Resource::TYPE_ANALYTICS_DEVICES => self::DEVICES[\strtolower($value)] ?? \strtolower($value),
            Resource::TYPE_ANALYTICS_SOURCES => self::SOURCES[\strtolower($value)] ?? \strtolower($value),
            Resource::TYPE_ANALYTICS_CHANNELS => self::CHANNELS[\strtolower($value)] ?? \strtolower($value),
            Resource::TYPE_ANALYTICS_HOSTNAMES => $value === '(none)' ? '' : $value,
            default => $value,
        };
    }
}

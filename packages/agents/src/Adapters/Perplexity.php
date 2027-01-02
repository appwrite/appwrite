<?php

namespace Utopia\Agents\Adapters;

/**
 * Perplexity Sonar, over its OpenAI-compatible API.
 */
class Perplexity extends Compatible
{
    protected const string ENDPOINT = 'https://api.perplexity.ai/chat/completions';

    public function getName(): string
    {
        return 'perplexity';
    }

    protected function tokens(): string
    {
        return 'max_tokens';
    }

    protected function headers(): array
    {
        $headers = parent::headers();
        if (strtolower((string) parse_url($this->endpoint, \PHP_URL_HOST)) === 'api.perplexity.ai') {
            $headers['X-Pplx-Integration'] = 'appwrite';
        }

        return $headers;
    }
}

<?php

namespace Appwrite\Network\Validator;

use Appwrite\Network\Platform;
use Utopia\Validator\Hostname;
use Utopia\Validator\Validator;

class Origin extends Validator
{
    private const string SCHEME_CHARACTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+.-';

    protected ?string $scheme = null;
    protected ?string $host = null;
    protected string $origin = '';
    protected bool $insecure = false;

    /**
     * Constructor
     *
     * @param array<string> $allowedHostnames
     * @param array<string> $allowedSchemes
     * @param bool $requireHttps Refuse plain `http` unless the host is loopback. Set it when the deployment forces HTTPS.
     */
    public function __construct(protected array $allowedHostnames, protected array $allowedSchemes, protected bool $requireHttps = false)
    {
    }

    public function setAllowedHostnames(array $allowedHostnames): self
    {
        $this->allowedHostnames = $allowedHostnames;
        return $this;
    }

    public function setAllowedSchemes(array $allowedSchemes): self
    {
        $this->allowedSchemes = $allowedSchemes;
        return $this;
    }

    public function getAllowedHostnames(): array
    {
        return $this->allowedHostnames;
    }

    public function getAllowedSchemes(): array
    {
        return $this->allowedSchemes;
    }

    /**
     * Check if Origin is valid.
     * @param mixed $origin The Origin URI.
     * @return bool
     */
    public function isValid($origin): bool
    {
        if (!is_string($origin) || empty($origin)) {
            return false;
        }

        $this->origin = $origin;
        $this->scheme = null;
        $this->host = null;
        $this->insecure = false;

        $this->scheme = $this->parseScheme($origin);
        $this->host = strtolower(parse_url($origin, PHP_URL_HOST) ?? '');

        // parse_url() and browser URL parsers split http(s) authority differently
        // when it contains `\`. Require host[:port] so both agree on the host.
        if ($this->isHttpScheme($this->scheme) && !$this->hasNormalizedAuthority($origin)) {
            return false;
        }

        // Anyone on the network path can read or forge plain http, so a deployment
        // that forces HTTPS accepts it only from the device itself
        if ($this->requireHttps && $this->scheme === Platform::SCHEME_HTTP && !$this->isLoopback($this->host)) {
            $this->insecure = true;
            return false;
        }

        $webPlatforms = [
            Platform::SCHEME_HTTP,
            Platform::SCHEME_HTTPS,
            Platform::SCHEME_CHROME_EXTENSION,
            Platform::SCHEME_FIREFOX_EXTENSION,
            Platform::SCHEME_SAFARI_EXTENSION,
            Platform::SCHEME_EDGE_EXTENSION,
            Platform::SCHEME_TAURI,
            Platform::SCHEME_CAPACITOR,
        ];
        if (in_array($this->scheme, $webPlatforms, true)) {
            $validator = new Hostname($this->allowedHostnames);
            if ($validator->isValid($this->host)) {
                return true;
            }

            /* Fall back to the alias, see Platform::LOOPBACK_ALIASES */
            return in_array($this->host, Platform::LOOPBACK_ALIASES, true)
                && $validator->isValid(Platform::LOOPBACK_HOSTNAME);
        }

        if (!empty($this->scheme) && in_array($this->scheme, $this->allowedSchemes, true)) {
            return true;
        }

        return false;
    }

    /**
     * Get Description
     * @return string
     */
    public function getDescription(): string
    {
        $platform = $this->scheme ? Platform::getNameByScheme($this->scheme) : '';
        $host = $this->host ? '(' . $this->host . ')' : '';

        if (empty($this->host) && empty($this->scheme)) {
            return 'Invalid Origin.';
        }

        if ($this->insecure) {
            return 'Invalid Origin. This server only accepts https origins, except for localhost. Use https://' . $this->host . ' instead.';
        }

        if (empty($platform)) {
            return 'Invalid Scheme. The scheme used (' . $this->scheme . ') in the Origin (' . $this->origin . ') is not supported. If you are using a custom scheme, please change it to `appwrite-callback-<PROJECT_ID>`';
        }

        return 'Invalid Origin. Register your new client ' . $host . ' as a new '
            . $platform . ' platform on your project console dashboard';
    }

    /**
     * Is array
     * @return bool
     */
    public function isArray(): bool
    {
        return false;
    }

    /**
     * Get Type
     * @return string
     */
    public function getType(): string
    {
        return self::TYPE_STRING;
    }

    /**
     * Parses the scheme from a URI string.
     *
     * @param string $uri The URI string to parse.
     * @return string|null The extracted scheme string (e.g., "http", "exp", "mailto")
     */
    public function parseScheme(string $uri): ?string
    {
        $uri = trim($uri);
        if ($uri === '') {
            return null; // No scheme in empty string
        }

        $scheme = parse_url($uri, PHP_URL_SCHEME);
        if ($scheme === false) {
            $length = strspn($uri, self::SCHEME_CHARACTERS);
            if ($length > 0 && ctype_alpha($uri[0]) && ($uri[$length] ?? '') === ':') {
                return substr($uri, 0, $length);
            } else {
                return null;
            }
        } else {
            return $scheme;
        }
    }

    /**
     * Browsers resolve `*.localhost` to loopback (RFC 6761 6.3) and treat it as a secure context.
     */
    protected function isLoopback(?string $host): bool
    {
        return Platform::isLoopback($host ?? '');
    }

    private function isHttpScheme(?string $scheme): bool
    {
        return $scheme === Platform::SCHEME_HTTP
            || $scheme === Platform::SCHEME_HTTPS;
    }

    private function hasNormalizedAuthority(string $origin): bool
    {
        $marker = '://';
        $start = strpos($origin, $marker);
        if ($start === false) {
            return false;
        }

        $start += strlen($marker);
        $authority = substr($origin, $start, strcspn($origin, '/?#', $start));
        if ($authority === '') {
            return false;
        }

        if (str_contains($authority, '\\') || str_contains($authority, '@')) {
            return false;
        }

        $length = strlen($authority);
        for ($i = 0; $i < $length; $i++) {
            if (ctype_cntrl($authority[$i])) {
                return false;
            }
        }

        return true;
    }
}

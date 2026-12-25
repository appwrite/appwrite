<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Config\Config;
use Utopia\Database\Document;

class Project extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PROJECT);
    }

    /**
     * Filter document structure
     *
     * @return Document
     */
    public function filter(Document $document): Document
    {
        $this->expandSmtpFields($document);
        $this->expandServices($document);
        $this->expandProtocols($document);
        $this->expandAuthMethods($document);
        $this->expandConsoleAccessedAt($document);
        $document->setAttribute('wafEnabled', (bool) $document->getAttribute('wafEnabled', false));

        $onboarding = $document->getAttribute('onboarding', []);
        if (\is_array($onboarding) && empty($onboarding)) {
            $document->setAttribute('onboarding', new \stdClass());
        }

        $prefs = $document->getAttribute('prefs', []);
        if (\is_array($prefs) && empty($prefs)) {
            $document->setAttribute('prefs', new \stdClass());
        }

        return $document;
    }

    private function expandConsoleAccessedAt(Document $document): void
    {
        $document->setAttribute('consoleAccessedAt', $document->getAttribute('accessedAt', ''));
    }

    private function expandSmtpFields(Document $document): void
    {
        if (!$document->isSet('smtp')) {
            return;
        }

        $smtp = $document->getAttribute('smtp', []);

        $document->setAttribute('smtpEnabled', $smtp['enabled'] ?? false);
        $document->setAttribute('smtpSenderEmail', $smtp['senderEmail'] ?? '');
        $document->setAttribute('smtpSenderName', $smtp['senderName'] ?? '');
        $document->setAttribute('smtpReplyToEmail', $smtp['replyToEmail'] ?? $smtp['replyTo'] ?? ''); // Includes backwards compatibility
        $document->setAttribute('smtpReplyToName', $smtp['replyToName'] ?? '');
        $document->setAttribute('smtpHost', $smtp['host'] ?? '');
        $document->setAttribute('smtpPort', (int) ($smtp['port'] ?? 0));
        $document->setAttribute('smtpUsername', $smtp['username'] ?? '');
        $document->setAttribute('smtpPassword', ''); // Write-only: never expose the stored value
        $document->setAttribute('smtpSecure', $smtp['secure'] ?? '');
    }

    private function expandServices(Document $document): void
    {
        $values = $document->getAttribute('services', []);
        $services = [];

        foreach (Config::getParam('services', []) as $id => $service) {
            if (!$service['optional']) {
                continue;
            }

            $services[] = new Document([
                '$id' => $id,
                'enabled' => $values[$service['key']] ?? true,
            ]);
        }

        $document->setAttribute('services', $services);
    }

    private function expandProtocols(Document $document): void
    {
        $values = $document->getAttribute('apis', []);
        $protocols = [];

        foreach (Config::getParam('protocols', []) as $id => $api) {
            $protocols[] = new Document([
                '$id' => $id,
                'enabled' => $values[$api['key']] ?? true,
            ]);
        }

        $document->setAttribute('protocols', $protocols);
    }

    private function expandAuthMethods(Document $document): void
    {
        $values = $document->getAttribute('auths', []);
        $authMethods = [];

        foreach (Config::getParam('auth', []) as $id => $method) {
            $authMethods[] = new Document([
                '$id' => $id,
                'enabled' => $values[$method['key']] ?? $method['enabled'] ?? true,
            ]);
        }

        $document->setAttribute('authMethods', $authMethods);
    }
}

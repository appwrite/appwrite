<?php

namespace Appwrite\SDK;

use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Swoole\Http\Response as HttpResponse;

class Method
{
    public static array $processed = [];

    public static array $errors = [];

    /** @var list<string>|null Null derives membership from auth; an explicit empty list stays empty. */
    protected ?array $platforms = null;

    /**
     * Initialise a new SDK method
     *
     * @param string $namespace
     * @param ?string $group
     * @param string $name
     * @param string $description
     * @param array<AuthType> $auth
     * @param array<SDKResponse> $responses
     * @param ContentType $contentType
     * @param MethodType|null $type
     * @param Deprecated|null $deprecated
     * @param array|bool $hide
     * @param bool $packaging
     * @param ContentType $requestType
     * @param array<Parameter> $parameters
     * @param array $additionalParameters
     * @param string $summary
     * @param bool $public Whether this method should be rendered on the website/documentation
     * @param array<string> $locationAuth Security scheme keys for location-type methods: first is the required project binding; additional keys supplement the base auth as an optional alternative
     * @param array<string, array{summary?: string, value: array<string, mixed>}> $requestExamples Named OpenAPI request-body examples
     */
    public function __construct(
        protected string $namespace,
        protected ?string $group,
        protected string $name,
        protected string $description,
        protected array $auth,
        protected array $responses,
        protected ContentType $contentType = ContentType::JSON,
        protected ?MethodType $type = null,
        protected ?Deprecated $deprecated = null,
        protected array|bool $hide = false,
        protected bool $packaging = false,
        protected ContentType $requestType = ContentType::JSON,
        protected array $parameters = [],
        protected array $additionalParameters = [],
        protected string $summary = '',
        protected bool $public = true,
        protected array $locationAuth = [],
        protected array $requestExamples = [],
        protected ?string $additionalDescription = null
    ) {
        $this->validateMethod($name, $namespace);
        $this->validateAuthTypes($auth);
        $this->validateDescription($description);

        foreach ($responses as $response) {
            $this->validateResponseModel($response->getModel());
            $this->validateNoContent($response);
        }
    }

    protected function getRouteName(): string
    {
        return $this->namespace . '.' . $this->name;
    }

    protected function validateMethod(string $name, string $namespace): void
    {
        if (\in_array($this->getRouteName(), self::$processed)) {
            self::$errors[] = "Error with {$this->getRouteName()} method: Method already exists in namespace {$namespace}";
        }

        self::$processed[] = $this->getRouteName();
    }

    protected function validateAuthTypes(array $authTypes): void
    {
        foreach ($authTypes as $authType) {
            if (!($authType instanceof AuthType)) {
                self::$errors[] = "Error with {$this->getRouteName()} method: Invalid auth type";
            }
        }
    }

    protected function validateDescription(string $description): void
    {
        if (empty($description)) {
            self::$errors[] = "Error with {$this->getRouteName()} method: Description label is empty";
            return;
        }

        if (\str_ends_with($description, '.md')) {
            $path = $this->getDescriptionFilePath() ?: $this->getDescription();

            if (empty($path)) {
                self::$errors[] = "Error with {$this->getRouteName()} method: Description file not found at {$description}";
                return;
            }
        }
    }

    protected function validateResponseModel(string|array $responseModel): void
    {
        $response = new Response(new HttpResponse());

        if (!\is_array($responseModel)) {
            $responseModel = [$responseModel];
        }

        foreach ($responseModel as $model) {
            try {
                $response->getModel($model);
            } catch (\Exception $e) {
                self::$errors[] = "Error with {$this->getRouteName()} method: Invalid response model, make sure the model has been defined in Response.php";
            }
        }
    }

    protected function validateNoContent(SDKResponse $response): void
    {
        if ($response->getCode() === 204) {
            if ($response->getModel() !== Response::MODEL_NONE) {
                self::$errors[] = "Error with {$this->getRouteName()} method: Response code 204 must have response model 'none'";
            }
        }
    }

    public function getNamespace(): string
    {
        return $this->namespace;
    }

    public function getGroup(): ?string
    {
        return $this->group;
    }

    public function getMethodName(): string
    {
        return $this->name;
    }

    public function getSummary(): string
    {
        return $this->summary;
    }

    /** Inline description for the x-appwrite.methods entry, when present. */
    public function getAdditionalDescription(): ?string
    {
        return $this->additionalDescription;
    }

    public function getDescription(): string
    {
        return $this->description;
    }

    /**
     * This method returns the absolute path to the description file returning null if the file does not exist.
     *
     * @return string|null
     */
    public function getDescriptionFilePath(): ?string
    {
        return \realpath(__DIR__ . '/../../../' . $this->getDescription()) ?: null;
    }

    public function getAuth(): array
    {
        return $this->auth;
    }

    /**
     * @return array<SDKResponse>
     */
    public function getResponses(): array
    {
        return $this->responses;
    }

    public function getContentType(): ContentType
    {
        return $this->contentType;
    }

    public function getType(): ?MethodType
    {
        return $this->type;
    }

    public function isDeprecated(): bool
    {
        return $this->deprecated !== null;
    }

    public function getDeprecated(): ?Deprecated
    {
        return $this->deprecated;
    }

    public function isHidden(): bool|array
    {
        return $this->hide;
    }

    /**
     * @param list<string> $platforms Auth membership resolved by the active specs producer.
     */
    public function setPlatforms(array $platforms): self
    {
        $this->platforms = $platforms;
        return $this;
    }

    /**
     * @return list<string> Eligible platforms, independent of the currently selected spec platform.
     */
    public function getPlatforms(): array
    {
        $hide = $this->isHidden();
        if ($hide === true || empty($this->getNamespace())) {
            return [];
        }

        $platforms = $this->platforms ?? \array_filter(\array_map(
            fn ($auth) => $auth instanceof AuthType ? $auth->getPlatform() : null,
            $this->getAuth()
        ));

        return \array_values(\array_unique(\array_diff($platforms, \is_array($hide) ? $hide : [])));
    }

    public function isPackaging(): bool
    {
        return $this->packaging;
    }

    public function getRequestType(): ContentType
    {
        return $this->requestType;
    }

    /**
     * @return array<Parameter>
     */
    public function getParameters(): array
    {
        return $this->parameters;
    }

    public function getAdditionalParameters(): array
    {
        return $this->additionalParameters;
    }

    /**
     * @return array<string, array{summary?: string, value: array<string, mixed>}>
     */
    public function getRequestExamples(): array
    {
        return $this->requestExamples;
    }

    public function getLocationAuth(): array
    {
        return $this->locationAuth;
    }

    public function setNamespace(string $namespace): self
    {
        $this->namespace = $namespace;
        return $this;
    }

    public function setType(?MethodType $type): self
    {
        $this->type = $type;
        return $this;
    }

    public function isPublic(): bool
    {
        return $this->public;
    }

    public static function getErrors(): array
    {
        return self::$errors;
    }
}

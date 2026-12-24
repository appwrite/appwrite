<?php

namespace Appwrite\Auth\Validator;

/**
 * PasswordStrength.
 *
 * Validates password complexity rules.
 */
class PasswordStrength extends Password
{
    private const string UPPERCASE = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
    private const string LOWERCASE = 'abcdefghijklmnopqrstuvwxyz';
    private const string DIGITS = '0123456789';
    // Invisible, and whitespace to PCRE; kept out of the symbol count.
    private const string VOWEL_SEPARATOR = "\u{180E}";
    private const array NUMBERS = [
        \IntlChar::CHAR_CATEGORY_DECIMAL_DIGIT_NUMBER,
        \IntlChar::CHAR_CATEGORY_LETTER_NUMBER,
        \IntlChar::CHAR_CATEGORY_OTHER_NUMBER,
    ];

    protected int $min;
    protected bool $uppercase;
    protected bool $lowercase;
    protected bool $number;
    protected bool $symbols;

    public function __construct(array $policy = [], bool $allowEmpty = false)
    {
        parent::__construct($allowEmpty);

        $this->min = $policy['min'] ?? 8;
        $this->uppercase = $policy['uppercase'] ?? false;
        $this->lowercase = $policy['lowercase'] ?? false;
        $this->number = $policy['number'] ?? false;
        $this->symbols = $policy['symbols'] ?? false;
    }

    public function getDescription(): string
    {
        $requirements = [
            'between ' . $this->min . ' and 256 characters long',
        ];

        if ($this->uppercase) {
            $requirements[] = 'include an uppercase letter';
        }

        if ($this->lowercase) {
            $requirements[] = 'include a lowercase letter';
        }

        if ($this->number) {
            $requirements[] = 'include a number';
        }

        if ($this->symbols) {
            $requirements[] = 'include a symbol';
        }

        return 'Password must be ' . \implode(', ', $requirements) . '.';
    }

    /**
     * @param mixed $value
     */
    public function isValid($value): bool
    {
        if (!parent::isValid($value)) {
            return false;
        }

        if ($this->allowEmpty && \strlen($value) === 0) {
            return true;
        }

        if (\strlen($value) < $this->min) {
            return false;
        }

        if ($this->uppercase && \strpbrk($value, self::UPPERCASE) === false) {
            return false;
        }

        if ($this->lowercase && \strpbrk($value, self::LOWERCASE) === false) {
            return false;
        }

        if ($this->number && \strpbrk($value, self::DIGITS) === false) {
            return false;
        }

        if ($this->symbols && !$this->hasSymbol($value)) {
            return false;
        }

        return true;
    }

    /**
     * A symbol is any character that is not a letter, a number or whitespace, in any script.
     */
    private function hasSymbol(string $value): bool
    {
        if (!\mb_check_encoding($value, 'UTF-8')) {
            return false;
        }

        foreach (\mb_str_split($value) as $character) {
            $isNumber = \in_array(\IntlChar::charType($character), self::NUMBERS, true);
            $isSpace = \IntlChar::isUWhiteSpace($character) || $character === self::VOWEL_SEPARATOR;
            if (!\IntlChar::isalpha($character) && !$isNumber && !$isSpace) {
                return true;
            }
        }

        return false;
    }
}

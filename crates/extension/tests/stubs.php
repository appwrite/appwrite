<?php

// The stubs that PHPStan and editors read in place of the classes the extension registers: each
// class a stub declares, loaded under a namespace of its own, must reflect as the registered class
// does, constant for constant, property for property and method for method. Arguments: the stub
// files and directories. Prints each difference and exits 1 when there is one.

const PREFIX = 'Stub\\';

/** @var array<string, string> The file of each class the stubs declare, by name. */
$files = [];

/**
 * `$source` with every namespace it declares or names fully under PREFIX, and the classes it
 * declares.
 *
 * @return array{string, list<string>}
 */
function prefixed(string $source): array
{
    $out = '';
    $classes = [];
    $namespace = '';
    $tokens = token_get_all($source);
    foreach ($tokens as $index => $token) {
        [$id, $text] = is_array($token) ? $token : [null, $token];
        $previous = $index;
        do {
            $previous--;
        } while ($previous >= 0 && is_array($tokens[$previous]) && $tokens[$previous][0] === T_WHITESPACE);
        $after = $previous >= 0 && is_array($tokens[$previous]) ? $tokens[$previous][0] : null;
        if ($after === T_NAMESPACE && in_array($id, [T_STRING, T_NAME_QUALIFIED], true)) {
            $namespace = $text;
            $text = PREFIX . $text;
        } elseif ($after === T_USE && in_array($id, [T_STRING, T_NAME_QUALIFIED], true) && str_starts_with($text, 'Utopia')) {
            $text = PREFIX . $text;
        } elseif ($id === T_NAME_FULLY_QUALIFIED && str_starts_with($text, '\\Utopia\\')) {
            $text = '\\' . PREFIX . substr($text, 1);
        } elseif ($id === T_STRING && in_array($after, [T_CLASS, T_INTERFACE, T_ENUM, T_TRAIT], true)) {
            $classes[] = ltrim($namespace . '\\' . $text, '\\');
        }
        $out .= $text;
    }

    return [$out, $classes];
}

foreach (array_slice($argv, 1) as $path) {
    $found = is_dir($path)
        ? iterator_to_array(new RecursiveIteratorIterator(new RecursiveDirectoryIterator($path, FilesystemIterator::SKIP_DOTS)))
        : [$path => null];
    foreach (array_keys($found) as $file) {
        if (str_ends_with($file, '.php')) {
            foreach (prefixed(file_get_contents($file))[1] as $class) {
                $files[$class] = $file;
            }
        }
    }
}
// A stub class loads its file; a class no stub declares is the registered one.
spl_autoload_register(function (string $name) use ($files): void {
    if (!str_starts_with($name, PREFIX)) {
        return;
    }
    $name = substr($name, strlen(PREFIX));
    if (isset($files[$name])) {
        eval('?>' . prefixed(file_get_contents($files[$name]))[0]);
    } elseif (class_exists($name) || interface_exists($name) || enum_exists($name)) {
        class_alias($name, PREFIX . $name);
    }
});

/** A type as `$class` declares it, without PREFIX and with the class itself as `self`. */
function type(?ReflectionType $type, ReflectionClass $class): ?string
{
    $self = str_replace(PREFIX, '', $class->getName());

    return $type === null ? null : str_replace($self, 'self', str_replace(PREFIX, '', (string) $type));
}

/** A default value as it evaluates: a stub may name a constant where the extension has its value. */
function value(ReflectionParameter|ReflectionProperty $of): ?string
{
    $declared = $of instanceof ReflectionParameter ? $of->isDefaultValueAvailable() : $of->hasDefaultValue();

    return $declared ? str_replace(PREFIX, '', var_export($of->getDefaultValue(), true)) : null;
}

/** @return array<string, mixed> What reflection says of `$class`, for comparing. */
function shape(ReflectionClass $class): array
{
    $names = fn (array $names): array => array_map(fn (string $name) => str_replace(PREFIX, '', $name), $names);
    $shape = [
        'modifiers' => Reflection::getModifierNames($class->getModifiers()),
        'kind' => $class->isInterface() ? 'interface' : ($class->isEnum() ? 'enum' : 'class'),
        'parent' => $class->getParentClass() ? str_replace(PREFIX, '', $class->getParentClass()->getName()) : null,
        'interfaces' => $names($class->getInterfaceNames()),
    ];
    sort($shape['interfaces']);
    foreach ($class->getReflectionConstants() as $constant) {
        $value = $constant->getValue();
        $shape['constant ' . $constant->getName()] = [
            Reflection::getModifierNames($constant->getModifiers()),
            type($constant->getType(), $class),
            $value instanceof UnitEnum ? $value->name : var_export($value, true),
        ];
    }
    foreach ($class->getProperties() as $property) {
        $shape['property $' . $property->getName()] = [
            Reflection::getModifierNames($property->getModifiers()),
            type($property->getType(), $class),
            value($property),
        ];
    }
    foreach ($class->getMethods() as $method) {
        $parameters = array_map(fn (ReflectionParameter $parameter) => [
            $parameter->getName(),
            type($parameter->getType(), $class),
            $parameter->isOptional(),
            value($parameter),
            $parameter->isVariadic(),
            $parameter->isPassedByReference(),
            $names(array_map(fn (ReflectionAttribute $attribute) => $attribute->getName(), $parameter->getAttributes())),
        ], $method->getParameters());
        $shape['method ' . $method->getName()] = [
            Reflection::getModifierNames($method->getModifiers()),
            type($method->getReturnType() ?? $method->getTentativeReturnType(), $class),
            $parameters,
        ];
    }
    ksort($shape);

    return $shape;
}

$failed = false;
foreach ($files as $name => $file) {
    $exists = class_exists($name, false) || interface_exists($name, false) || enum_exists($name, false);
    $registered = $exists ? new ReflectionClass($name) : null;
    if ($registered?->getExtensionName() !== 'utopia') {
        echo "$file: the extension registers no $name\n";
        $failed = true;
        continue;
    }
    $registered = shape($registered);
    $stub = shape(new ReflectionClass(PREFIX . $name));
    foreach (array_unique([...array_keys($registered), ...array_keys($stub)]) as $key) {
        if (($registered[$key] ?? null) !== ($stub[$key] ?? null)) {
            echo "$name: $key\n  registered: ", json_encode($registered[$key] ?? null), "\n  stub:       ", json_encode($stub[$key] ?? null), "\n";
            $failed = true;
        }
    }
}
exit($failed ? 1 : 0);

# Utopia OpenAPI

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

OpenAPI 3.0 and 3.1 documents, read into one immutable, typed model.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-openapi = { git = "https://github.com/appwrite/appwrite" }
```

`Specification::parse` checks a JSON document and returns its metadata, operations, schemas and ways to authenticate. Names keep the order of the document, and every error names the JSON Pointer it was reading.

```rust
use utopia_openapi::Specification;

let specification = Specification::parse(&std::fs::read_to_string("openapi.json")?)?;

for operation in specification.operations() {
    println!("{} {}", operation.method.as_str(), operation.path);
}
```

## Schemas

A `Schema` holds what every schema shares, such as its description and default. Its `kind` holds the type and what is specific to it. With the `specification` from above:

```rust
use utopia_openapi::model::Kind;

for (name, schema) in &specification.schemas {
    if let Kind::Object(object) = &schema.kind {
        println!("{name}: {} properties", object.properties.len());
    }
}
```

References to schemas stay as they are, because schemas may be recursive. `specification.resolve_schema(schema)` follows one. References to parameters, responses, headers and examples are followed while reading.

Schemas, parameters, headers and operations are shared pointers, so `Arc::ptr_eq` tells whether two places hold the same one.

## Unions

- `string_enum` returns the string enumeration a `oneOf` or `anyOf` documents, with a name per value when its members have titles. `open` tells whether other strings are allowed.
- `conditional_references` returns the property values that select each model of a union.

## Differences from PHP

This crate ports [`utopia-php/openapi`](https://github.com/utopia-php/openapi). It does not read OpenAPI 2.0 (Swagger) documents.

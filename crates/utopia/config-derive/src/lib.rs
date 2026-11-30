//! `#[derive(Config)]` for `utopia-config`, which re-exports it and documents the attributes.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    Data, DeriveInput, Error, Expr, ExprLit, Field, Fields, GenericArgument, Ident, Lit, LitStr, PathArguments, Result,
    Token, Type, bracketed, parse_macro_input,
};

/// Implements `utopia_config::Config` for a struct with named fields.
#[proc_macro_derive(Config, attributes(key, config))]
pub fn config(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input).unwrap_or_else(Error::into_compile_error).into()
}

fn expand(input: &DeriveInput) -> Result<Tokens> {
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(input.span(), "Config can only be derived for a struct"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(input.span(), "Config can only be derived for a struct with named fields"));
    };
    let mut reads = Vec::new();
    let mut names = Vec::new();
    let mut locals = Vec::new();
    for field in &fields.named {
        let name = field.ident.as_ref().expect("a named field");
        // Not the field's own name: one called `reader` would shadow the reader.
        let local = format_ident!("__{name}");
        reads.push(read(field, &local)?);
        names.push(name);
        locals.push(local);
    }
    let name = &input.ident;
    let (generics, types, bounds) = input.generics.split_for_impl();
    Ok(quote! {
        impl #generics ::utopia_config::Config for #name #types #bounds {
            fn read(__reader: &mut ::utopia_config::Reader<'_>) -> ::core::option::Option<Self> {
                // Every field is read before any is missed, so every problem is recorded.
                #(#reads)*
                ::core::option::Option::Some(Self { #(#names: #locals?),* })
            }
        }
    })
}

/// The statement that reads `field` into `local`, an `Option` of the field's type.
fn read(field: &Field, local: &Ident) -> Result<Tokens> {
    let ty = &field.ty;
    let mut attributes =
        field.attrs.iter().filter(|attribute| attribute.path().is_ident("key") || attribute.path().is_ident("config"));
    let (Some(attribute), None) = (attributes.next(), attributes.next()) else {
        return Err(Error::new(field.span(), "a field needs one #[key(...)] or #[config] attribute"));
    };
    if attribute.path().is_ident("config") {
        let nested: Nested = match &attribute.meta {
            syn::Meta::Path(_) => Nested { path: None },
            _ => attribute.parse_args()?,
        };
        let path = option(&nested.path);
        return Ok(quote! {
            let #local: ::core::option::Option<#ty> = __reader.nested::<#ty>(#path);
        });
    }

    let key: Key = attribute.parse_args()?;
    if key.env.is_empty() && key.path.is_none() {
        return Err(Error::new(attribute.span(), "a key needs `env`, `path` or both"));
    }
    let (env, path) = (&key.env, option(&key.path));
    let source = quote! { ::utopia_config::Key { env: &[#(#env),*], path: #path } };

    let optional = inner(ty, "Option");
    let value = optional.unwrap_or(ty);
    let rule = match (&key.validator, inner(value, "Vec")) {
        (Some(validator), Some(item)) => {
            quote! { ::utopia_config::list(::utopia_config::check::<_, #item>(#validator)) }
        }
        (Some(validator), None) => quote! { ::utopia_config::check::<_, #value>(#validator) },
        (None, Some(item)) => quote! { ::utopia_config::list(::utopia_config::parse::<#item>) },
        (None, None) => quote! { ::utopia_config::parse::<#value> },
    };
    Ok(match (optional, &key.default) {
        (Some(_), Some(default)) => {
            return Err(Error::new(default.span(), "an Option field has no default: it is None when left out"));
        }
        (Some(_), None) => quote! {
            let #local: ::core::option::Option<#ty> = __reader.optional(#source, #rule);
        },
        (None, Some(default)) => {
            // A string literal is a default for any type made from one, such as String.
            let default = match default {
                Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => quote! { ::core::convert::From::from(#text) },
                default => quote! { #default },
            };
            quote! {
                let #local: ::core::option::Option<#ty> = __reader
                    .optional(#source, #rule)
                    .map(|value: ::core::option::Option<#ty>| value.unwrap_or_else(|| #default));
            }
        }
        (None, None) => quote! {
            let #local: ::core::option::Option<#ty> = __reader.required(#source, #rule);
        },
    })
}

/// `Some("text")` or `None`, as tokens.
fn option(text: &Option<LitStr>) -> Tokens {
    match text {
        Some(text) => quote! { ::core::option::Option::Some(#text) },
        None => quote! { ::core::option::Option::None },
    }
}

/// `T` of a type written `wrapper<T>`, such as `Option<T>` or `Vec<T>`.
fn inner<'a>(ty: &'a Type, wrapper: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let segment = path.path.segments.last()?;
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    match (segment.ident == wrapper, arguments.args.len(), arguments.args.first()?) {
        (true, 1, GenericArgument::Type(inner)) => Some(inner),
        _ => None,
    }
}

/// `#[config(path = "a")]`.
struct Nested {
    path: Option<LitStr>,
}

impl Parse for Nested {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let name: Ident = input.parse()?;
        if name != "path" {
            return Err(Error::new(name.span(), "expected `path`"));
        }
        input.parse::<Token![=]>()?;
        Ok(Self { path: Some(input.parse()?) })
    }
}

/// `#[key(env = "NAME", path = "a.b", Validator, default = value)]`, in any order.
struct Key {
    env: Vec<LitStr>,
    path: Option<LitStr>,
    validator: Option<Expr>,
    default: Option<Expr>,
}

impl Parse for Key {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut key = Self { env: Vec::new(), path: None, validator: None, default: None };
        while !input.is_empty() {
            // `name = value`; anything else is the validator, an expression.
            if input.peek(Ident) && input.peek2(Token![=]) && !input.peek2(Token![==]) {
                let name: Ident = input.parse()?;
                input.parse::<Token![=]>()?;
                if name == "env" && input.peek(syn::token::Bracket) {
                    let names;
                    bracketed!(names in input);
                    key.env = Punctuated::<LitStr, Token![,]>::parse_terminated(&names)?.into_iter().collect();
                } else if name == "env" {
                    key.env = vec![input.parse()?];
                } else if name == "path" {
                    key.path = Some(input.parse()?);
                } else if name == "default" {
                    key.default = Some(input.parse()?);
                } else {
                    return Err(Error::new(name.span(), "expected `env`, `path`, `default` or a validator"));
                }
            } else {
                let validator: Expr = input.parse()?;
                if key.validator.is_some() {
                    return Err(Error::new(validator.span(), "a key has one validator"));
                }
                key.validator = Some(validator);
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(key)
    }
}

//! Procedural macro backing the `validatable` crate.
//!
//! Do not depend on this crate directly; use the [`Validatable`] derive
//! re-exported by the `validatable` crate.

mod generic;
mod newtype;

use proc_macro2::Span;
use proc_macro_crate::{crate_name, FoundCrate};
use quote::quote;

use generic::*;
use newtype::*;
use proc_macro::TokenStream;
use syn::{
    parse_macro_input, parse_quote, punctuated::Punctuated, Attribute, DeriveInput, GenericParam,
    Generics, Ident, Path, Token, Type, TypeParam, TypeParamBound, WherePredicate,
};

pub(crate) fn reject_validatable_attrs(attrs: &[Attribute], message: &str) -> syn::Result<()> {
    match attrs
        .iter()
        .find(|attr| attr.path().is_ident("validatable"))
    {
        Some(attr) => Err(syn::Error::new_spanned(attr, message)),
        None => Ok(()),
    }
}

fn resolve_crate_path() -> Path {
    match crate_name("validatable") {
        Ok(FoundCrate::Name(name)) => {
            let ident = Ident::new(&name, Span::call_site());
            parse_quote!(::#ident)
        }
        Ok(FoundCrate::Itself) | Err(_) => parse_quote!(::validatable),
    }
}

/// Derives the plumbing that connects the `Plain`, `Input`, and `Form`
/// representations of a data type.
///
/// The derive supports two kinds of types:
///
/// # Family mode
///
/// A struct or enum with exactly one generic parameter bound by
/// `FieldFamily` (inline or in a `where` clause). Fields mentioning the
/// family parameter — `Field<F, T>`, `FieldWith<F, ..>`, or a nested
/// derived type `Inner<F>` — change representation per family; all other
/// fields stay the same in all three representations (they must implement
/// `Default` and `Clone`).
///
/// ```ignore
/// #[derive(Validatable, PartialEq, Clone, Serialize, Deserialize, Debug)]
/// struct User<F: FieldFamily> {
///     name: Field<F, String>, // String / String / Edit<String>
///     age: Field<F, u8>,      // u8 / String / Edit<String>
///     version: u32,           // u32 in all three representations
/// }
/// ```
///
/// For a type `T`, the derive implements:
///
/// * `Validatable<T<Input>, T<Form>>` (and `…Edit<T<Form>>`) for `T<Plain>`
/// * `ValidatableForm<T<Plain>, T<Input>>` for `T<Form>`
/// * `ValidatableInput<T<Plain>, T<Form>>` for `T<Input>`
/// * `DefaultInputType` for `T<Plain>` (so `T` nests as a field of other
///   derived types)
/// * `Default` for `T<Form>` and `T<Input>`
/// * lossless `From` conversions: `Plain → Input`, `Plain → Form`,
///   `Input → Form`, and `Form → Input`
///
/// For an enum, the default input is the **first variant** (with its fields
/// set to their default inputs).
///
/// Do not also write `#[derive(Default)]` on the same type: the derive
/// above already implements `Default` for `T<Form>` and `T<Input>`, and a
/// second, derived `Default` impl for the same generic type conflicts with
/// it (`E0119`).
///
/// ## Attributes
///
/// * `#[validatable(custom_validate)]` (on the type) — route `validate()`
///   through your `CustomValidate` implementation on `T<Form>` for
///   cross-field rules.
/// * `#[validatable(default = expr)]` (on a field) — use `expr` (a value of
///   the field's `Plain` type) instead of the built-in default input.
///
/// # Newtype mode
///
/// A single-field tuple struct without a family parameter. The derive
/// forwards `ValidatableValue` and `DefaultInputType` to the inner type, so
/// the newtype can be used as a field of a family-mode type:
///
/// ```ignore
/// #[derive(Validatable, PartialEq, Clone, Serialize, Deserialize, Debug)]
/// struct UserId(Validated<u64, Trim>);
/// ```
///
/// See the `validatable` crate documentation for complete, tested examples.
#[proc_macro_derive(Validatable, attributes(validatable))]
pub fn derive(input: TokenStream) -> TokenStream {
    let crate_id = resolve_crate_path();
    let mut input = parse_macro_input!(input as DeriveInput);

    match get_family_params(&mut input.generics, "FieldFamily") {
        Err(e) => TokenStream::from(e.to_compile_error()),
        Ok(Some((family_param, before, after))) => {
            derive_generic(input, crate_id, family_param, before, after)
        }
        Ok(None) => {
            if let Some(content_type) = is_newtype_struct(&input) {
                if let Err(e) = reject_validatable_attrs(
                    &input.attrs,
                    "#[validatable(..)] attributes are not supported on newtype-mode structs; \
                     #[validatable(custom_validate)] only applies to types with a \
                     FieldFamily parameter",
                ) {
                    return TokenStream::from(e.to_compile_error());
                }
                if let syn::Data::Struct(s) = &input.data {
                    if let syn::Fields::Unnamed(fs) = &s.fields {
                        if let Some(field) = fs.unnamed.first() {
                            if let Err(e) = reject_validatable_attrs(
                                &field.attrs,
                                "#[validatable(..)] attributes are not supported on \
                                 newtype-mode fields; #[validatable(default = ...)] only \
                                 applies to fields of types with a FieldFamily parameter",
                            ) {
                                return TokenStream::from(e.to_compile_error());
                            }
                        }
                    }
                }
                derive_newtype(input, crate_id, content_type)
            } else {
                TokenStream::from(
                    quote! {compile_error!("derive(Validatable) supports two modes: a type with a type family parameter (like <F: FieldFamily>) in generics, or a single-field tuple struct (newtype mode); this type matches neither");},
                )
            }
        }
    }
}

fn bounds_have_family(bounds: &Punctuated<TypeParamBound, Token![+]>, family_name: &str) -> bool {
    bounds.iter().any(|bound| match bound {
        TypeParamBound::Trait(b) => match b.path.segments.last() {
            Some(s) => s.ident == family_name,
            _ => false,
        },
        _ => false,
    })
}

type FamilyParams = (Ident, Vec<GenericParam>, Vec<GenericParam>);

fn get_family_params(
    generics: &mut Generics,
    family_name: &str,
) -> syn::Result<Option<FamilyParams>> {
    let where_family_idents: Vec<Ident> = generics
        .where_clause
        .iter()
        .flat_map(|w| w.predicates.iter())
        .filter_map(|predicate| match predicate {
            WherePredicate::Type(p) if bounds_have_family(&p.bounds, family_name) => {
                match &p.bounded_ty {
                    Type::Path(tp) if tp.qself.is_none() => tp.path.get_ident().cloned(),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();

    let mut family_param = None;
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut target = &mut before;

    for param in &generics.params {
        let f = match param {
            GenericParam::Type(TypeParam { ident, bounds, .. }) => {
                if bounds_have_family(bounds, family_name) || where_family_idents.contains(ident) {
                    Some(ident.clone())
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(f) = f {
            if family_param.is_some() {
                return Err(syn::Error::new(f.span(), "family parameter must be unique"));
            }
            family_param = Some(f);
            target = &mut after;
        } else {
            target.push(param.clone());
        }
    }

    let Some(family_param) = family_param else {
        return Ok(None);
    };

    if let Some(w) = generics.where_clause.as_mut() {
        let predicates = std::mem::take(&mut w.predicates);
        let mut kept = Punctuated::new();
        for predicate in predicates {
            let is_direct_family_bound = matches!(
                &predicate,
                WherePredicate::Type(p) if matches!(
                    &p.bounded_ty,
                    Type::Path(tp) if tp.qself.is_none() && tp.path.get_ident() == Some(&family_param)
                )
            );
            if is_direct_family_bound {
                continue;
            }
            if use_param_in_tokens(quote! {#predicate}, &family_param) {
                return Err(syn::Error::new_spanned(
                    &predicate,
                    format!(
                        "family parameter `{family_param}` cannot appear in a where-clause \
                         bound other than a direct `{family_param}: {family_name}` bound; move \
                         this bound onto the field type instead"
                    ),
                ));
            }
            kept.push(predicate);
        }
        w.predicates = kept;
    }
    if generics
        .where_clause
        .as_ref()
        .is_some_and(|w| w.predicates.is_empty())
    {
        generics.where_clause = None;
    }

    Ok(Some((family_param, before, after)))
}

fn is_newtype_struct(input: &DeriveInput) -> Option<Type> {
    match &input.data {
        syn::Data::Enum(_) => None,
        syn::Data::Union(_) => None,
        syn::Data::Struct(s) => match &s.fields {
            syn::Fields::Unnamed(fs) if fs.unnamed.len() == 1 => {
                fs.unnamed.first().map(|f| f.ty.clone())
            }
            _ => None,
        },
    }
}

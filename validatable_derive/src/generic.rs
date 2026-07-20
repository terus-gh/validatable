use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote, ToTokens};
use syn::{
    AngleBracketedGenericArguments, Attribute, Data, DataEnum, DataStruct, DeriveInput, Field,
    Fields, FieldsNamed, FieldsUnnamed, GenericArgument, GenericParam, Ident, Index, Meta,
    MetaList, Path, PathArguments, PathSegment, Type, TypePath,
};

struct ImplTraitsTokens {
    capture: TokenStream2,
    validate_from_function: TokenStream2,
    default_input_function: TokenStream2,
    into_input_function: TokenStream2,
    form_into_input_function: TokenStream2,
    input_into_form_function: TokenStream2,
}

pub fn derive_generic(
    input: DeriveInput,
    crate_id: Path,
    family_param: Ident,
    before: Vec<GenericParam>,
    after: Vec<GenericParam>,
) -> TokenStream {
    let type_id = input.ident.clone();
    let mut custom_validate = false;

    for attr in &input.attrs {
        if !attr.path().is_ident("validatable") {
            continue;
        }
        let valid = match &attr.meta {
            Meta::List(MetaList { tokens, .. }) => {
                let tokens: Vec<_> = tokens.clone().into_iter().collect();
                matches!(tokens.as_slice(),
                    [TokenTree::Ident(value)] if *value == "custom_validate")
            }
            _ => false,
        };
        if valid {
            custom_validate = true;
        } else {
            return TokenStream::from(
                syn::Error::new_spanned(
                    attr,
                    "unknown #[validatable(..)] attribute; expected #[validatable(custom_validate)]",
                )
                .to_compile_error(),
            );
        }
    }

    let to_name = |p: &GenericParam| match p {
        GenericParam::Lifetime(l) => l.lifetime.to_token_stream(),
        GenericParam::Type(t) => t.ident.to_token_stream(),
        GenericParam::Const(c) => c.ident.to_token_stream(),
    };

    let before_names: Vec<_> = before.iter().map(to_name).collect();
    let after_names: Vec<_> = after.iter().map(to_name).collect();

    let render_params = |name: Ident| {
        let comma_before = if before.is_empty() {
            TokenStream2::new()
        } else {
            quote! {,}
        };
        let comma_after = if after.is_empty() {
            TokenStream2::new()
        } else {
            quote! {,}
        };
        quote! {#type_id<#(#before_names),* #comma_before #crate_id::#name #comma_after #(#after_names),*>}
    };

    let type_plain = render_params(format_ident!("Plain"));
    let type_form = render_params(format_ident!("Form"));
    let type_input = render_params(format_ident!("Input"));
    let free_params_braced = if before.is_empty() && after.is_empty() {
        TokenStream2::new()
    } else {
        let strip_default = |mut p: GenericParam| {
            match &mut p {
                GenericParam::Type(t) => {
                    t.eq_token = None;
                    t.default = None;
                }
                GenericParam::Const(c) => {
                    c.eq_token = None;
                    c.default = None;
                }
                GenericParam::Lifetime(_) => {}
            }
            p
        };
        let ps: Vec<_> = before
            .iter()
            .chain(after.iter())
            .cloned()
            .map(strip_default)
            .collect();
        quote! {<#(#ps),*>}
    };

    let where_clause = match &input.generics.where_clause {
        None => TokenStream2::new(),
        Some(w) => quote! {#w},
    };

    let impl_traits_tokens = match input.data {
        Data::Struct(DataStruct { fields, .. }) => {
            let tokens = match fields {
                Fields::Named(FieldsNamed { named, .. }) => {
                    generate_struct_field_impl_traits_tokens(
                        &crate_id,
                        &type_id,
                        &family_param,
                        named.iter(),
                        None,
                    )
                }
                Fields::Unnamed(FieldsUnnamed { unnamed, .. }) => {
                    generate_struct_field_impl_traits_tokens(
                        &crate_id,
                        &type_id,
                        &family_param,
                        unnamed.iter(),
                        None,
                    )
                }
                Fields::Unit => {
                    return TokenStream::from(quote! {compile_error!("cannot derive unit struct");})
                }
            };
            match tokens {
                Ok(tokens) => tokens,
                Err(e) => return TokenStream::from(e.to_compile_error()),
            }
        }
        Data::Enum(DataEnum { variants, .. }) => {
            let mut validate_from_arm = Vec::new();
            let mut default_input_variants = Vec::new();
            let mut into_input_arm = Vec::new();
            let mut form_into_input_arm = Vec::new();
            let mut input_into_form_arm = Vec::new();

            for variant in variants {
                if let Err(e) = crate::reject_validatable_attrs(
                    &variant.attrs,
                    "#[validatable(..)] attributes are not supported on enum variants; \
                     move field-level attributes like #[validatable(default = ...)] onto \
                     the fields inside the variant",
                ) {
                    return TokenStream::from(e.to_compile_error());
                }
                let variant_ident = variant.ident;
                let (left_arm, tokens) = match variant.fields {
                    Fields::Named(FieldsNamed { named, .. }) => {
                        let tokens = match generate_struct_field_impl_traits_tokens(
                            &crate_id,
                            &type_id,
                            &family_param,
                            named.iter(),
                            Some(&variant_ident),
                        ) {
                            Ok(tokens) => tokens,
                            Err(e) => return TokenStream::from(e.to_compile_error()),
                        };
                        let capture = tokens.capture.clone();
                        (quote! {#type_id::#variant_ident{#capture}}, tokens)
                    }
                    Fields::Unnamed(FieldsUnnamed { unnamed, .. }) => {
                        let tokens = match generate_struct_field_impl_traits_tokens(
                            &crate_id,
                            &type_id,
                            &family_param,
                            unnamed.iter(),
                            Some(&variant_ident),
                        ) {
                            Ok(tokens) => tokens,
                            Err(e) => return TokenStream::from(e.to_compile_error()),
                        };
                        let capture = tokens.capture.clone();
                        (quote! {#type_id::#variant_ident(#capture)}, tokens)
                    }
                    Fields::Unit => (
                        quote! {#type_id::#variant_ident},
                        ImplTraitsTokens {
                            capture: quote! {},
                            validate_from_function: quote! {::core::option::Option::Some(#type_id::#variant_ident)},
                            default_input_function: quote! {#type_id::#variant_ident},
                            into_input_function: quote! {#type_id::#variant_ident},
                            form_into_input_function: quote! {#type_id::#variant_ident},
                            input_into_form_function: quote! {#type_id::#variant_ident},
                        },
                    ),
                };
                let ImplTraitsTokens {
                    capture: _,
                    validate_from_function,
                    default_input_function,
                    into_input_function,
                    form_into_input_function,
                    input_into_form_function,
                } = tokens;

                validate_from_arm.push(quote! {#left_arm => {#validate_from_function}});
                default_input_variants.push(default_input_function);
                into_input_arm.push(quote! {#left_arm => {#into_input_function}});
                form_into_input_arm.push(quote! {#left_arm => {#form_into_input_function}});
                input_into_form_arm.push(quote! {#left_arm => {#input_into_form_function}});
            }

            let new_valiant = match default_input_variants.first() {
                Some(v) => v,
                None => {
                    return TokenStream::from(quote! {compile_error!("cannot derive empty enum");})
                }
            };

            ImplTraitsTokens {
                capture: quote! {},
                validate_from_function: quote! {
                    match arg {
                        #(#validate_from_arm),*
                    }
                },
                default_input_function: quote! {
                    #new_valiant
                },
                into_input_function: quote! {
                    match self {
                        #(#into_input_arm),*
                    }
                },
                form_into_input_function: quote! {
                    match arg {
                        #(#form_into_input_arm),*
                    }
                },
                input_into_form_function: quote! {
                    match arg {
                        #(#input_into_form_arm),*
                    }
                },
            }
        }
        Data::Union(_) => {
            return TokenStream::from(quote! {compile_error!("cannot derive union");})
        }
    };
    let ImplTraitsTokens {
        capture: _,
        validate_from_function,
        default_input_function,
        into_input_function,
        form_into_input_function,
        input_into_form_function,
    } = impl_traits_tokens;

    let plain_as_validatable =
        quote! {<#type_plain as #crate_id::Validatable<#type_input, #type_form>>};

    let plain_inherent_impl = quote! {
        impl #free_params_braced #type_plain #where_clause {
            pub fn into_input(self) -> #type_input {
                #plain_as_validatable::into_input(self)
            }

            pub fn default_input() -> #type_input {
                #plain_as_validatable::default_input()
            }
        }
    };

    let derive_form = quote! {
        impl #free_params_braced #crate_id::ValidatableForm<#type_plain, #type_input> for #type_form #where_clause {}
    };

    let validate_from_original_function = validate_from_function.clone();

    let validate_from_function = if custom_validate {
        quote! {
            <#type_form as #crate_id::CustomValidate<#type_plain>>::custom_validate(arg)
        }
    } else {
        validate_from_function
    };

    let impl_block = quote! {
        impl #free_params_braced #crate_id::Validatable<#type_input, #type_form> for #type_plain #where_clause {
            fn validate_from(arg: &mut #type_form) -> ::core::option::Option<Self> {
                #validate_from_function
            }

            fn validate_from_original(arg: &mut #type_form) -> ::core::option::Option<Self> {
                #validate_from_original_function
            }

            fn default_input() -> #type_input {
                #default_input_function
            }

            fn into_input(self) -> #type_input {
                #into_input_function
            }

            fn form_into_input(arg: #type_form) -> #type_input {
                #form_into_input_function
            }

            fn input_into_form(arg: #type_input) -> #type_form {
                #input_into_form_function
            }
        }

        impl #free_params_braced #crate_id::Validatable<#type_input, #crate_id::Edit<#type_form>> for #type_plain #where_clause {
            fn validate_from(arg: &mut #crate_id::Edit<#type_form>) -> ::core::option::Option<Self> {
                #plain_as_validatable::validate_from(&mut arg.value)
            }

            fn validate_from_original(arg: &mut #crate_id::Edit<#type_form>) -> ::core::option::Option<Self> {
                #plain_as_validatable::validate_from_original(&mut arg.value)
            }

            fn default_input() -> #type_input {
                #plain_as_validatable::default_input()
            }

            fn into_input(self) -> #type_input {
                #plain_as_validatable::into_input(self)
            }

            fn form_into_input(arg: #crate_id::Edit<#type_form>) -> #type_input {
                #plain_as_validatable::form_into_input(arg.value)
            }

            fn input_into_form(arg: #type_input) -> #crate_id::Edit<#type_form> {
                #crate_id::Edit::from_input(#plain_as_validatable::input_into_form(arg))
            }
        }

        #plain_inherent_impl

        #derive_form

        impl #free_params_braced #crate_id::ValidatableInput<#type_plain, #type_form> for #type_input #where_clause {
        }

        impl #free_params_braced ::core::convert::From<#type_plain> for #type_form #where_clause {
            fn from(value: #type_plain) -> Self {
                #plain_as_validatable::into_form(value)
            }
        }

        impl #free_params_braced ::core::convert::From<#type_input> for #type_form #where_clause {
            fn from(value: #type_input) -> Self {
                #plain_as_validatable::input_into_form(value)
            }
        }

        impl #free_params_braced ::core::convert::From<#type_plain> for #type_input #where_clause {
            fn from(value: #type_plain) -> Self {
                #plain_as_validatable::into_input(value)
            }
        }

        impl #free_params_braced ::core::convert::From<#type_form> for #type_input #where_clause {
            fn from(value: #type_form) -> Self {
                #plain_as_validatable::form_into_input(value)
            }
        }

        impl #free_params_braced #crate_id::DefaultInputType for #type_plain #where_clause {
            type InputType = #type_input;
            type FormType = #crate_id::Edit<#type_form>;
        }

        impl #free_params_braced ::core::default::Default for #type_form #where_clause {
            fn default() -> Self {
                <#type_form as #crate_id::ValidatableForm<#type_plain, #type_input>>::new()
            }
        }

        impl #free_params_braced ::core::default::Default for #type_input #where_clause {
            fn default() -> Self {
                <#type_input as #crate_id::ValidatableInput<#type_plain, #type_form>>::new()
            }
        }
    };

    TokenStream::from(impl_block)
}

fn family_member_path(crate_id: &Path, name: &str) -> Path {
    let mut path = crate_id.clone();
    path.segments.push(PathSegment {
        ident: Ident::new(name, Span::call_site()),
        arguments: PathArguments::None,
    });
    path
}

fn replace_family_param(ty: Type, from: &Ident, to: &Path) -> Type {
    match ty {
        Type::Path(TypePath { qself, path }) => Type::Path(TypePath {
            qself,
            path: replace_family_param_path(path, from, to),
        }),
        _ => ty,
    }
}

fn replace_family_param_path(path: Path, from: &Ident, to: &Path) -> Path {
    let Path {
        mut leading_colon,
        segments,
    } = path;
    let mut new_segments = syn::punctuated::Punctuated::new();
    for (n, PathSegment { ident, arguments }) in segments.into_iter().enumerate() {
        let arguments = match arguments {
            PathArguments::None => PathArguments::None,
            PathArguments::AngleBracketed(AngleBracketedGenericArguments {
                colon2_token,
                lt_token,
                args,
                gt_token,
            }) => PathArguments::AngleBracketed(AngleBracketedGenericArguments {
                colon2_token,
                lt_token,
                args: args
                    .into_iter()
                    .map(|arg| match arg {
                        GenericArgument::Type(v) => {
                            GenericArgument::Type(replace_family_param(v, from, to))
                        }
                        _ => arg,
                    })
                    .collect(),
                gt_token,
            }),
            PathArguments::Parenthesized(p) => PathArguments::Parenthesized(p),
        };
        if n == 0 && ident == *from {
            leading_colon = to.leading_colon;
            let mut to_segments = to.segments.iter();
            let last = to_segments.next_back();
            for seg in to_segments {
                new_segments.push(seg.clone());
            }
            if let Some(last) = last {
                new_segments.push(PathSegment {
                    ident: last.ident.clone(),
                    arguments,
                });
            }
        } else {
            new_segments.push(PathSegment { ident, arguments });
        }
    }
    Path {
        leading_colon,
        segments: new_segments,
    }
}

fn use_param_in_type(ty: &Type, param: &Ident) -> bool {
    use_param_in_tokens(ty.to_token_stream(), param)
}

pub(crate) fn use_param_in_tokens(tokens: TokenStream2, param: &Ident) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Normal,
        AfterQuote,
        AfterColon,
        AfterPathSep,
    }

    let mut state = State::Normal;
    for token in tokens {
        state = match token {
            TokenTree::Ident(ident) => {
                if state != State::AfterQuote && state != State::AfterPathSep && ident == *param {
                    return true;
                }
                State::Normal
            }
            TokenTree::Group(group) => {
                if use_param_in_tokens(group.stream(), param) {
                    return true;
                }
                State::Normal
            }
            TokenTree::Punct(punct) => match (state, punct.as_char()) {
                (_, '\'') => State::AfterQuote,
                (State::AfterColon, ':') => State::AfterPathSep,
                (_, ':') => State::AfterColon,
                _ => State::Normal,
            },
            TokenTree::Literal(_) => State::Normal,
        };
    }
    false
}

fn field_attributes(attrs: &[Attribute]) -> Result<Option<TokenStream2>, syn::Error> {
    let mut result = None;
    for attr in attrs {
        if !attr.path().is_ident("validatable") {
            continue;
        }
        let value = match &attr.meta {
            Meta::List(ml) => {
                let tokens: Vec<_> = ml.tokens.clone().into_iter().collect();
                match tokens.as_slice() {
                    [TokenTree::Ident(ident), TokenTree::Punct(punct), rest @ ..]
                        if *ident == "default" && punct.as_char() == '=' && !rest.is_empty() =>
                    {
                        let rest_tokens: TokenStream2 = rest.iter().cloned().collect();
                        syn::parse2::<syn::Expr>(rest_tokens.clone())
                            .ok()
                            .map(|_| rest_tokens)
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        match value {
            Some(v) => {
                if result.is_some() {
                    return Err(syn::Error::new_spanned(
                        attr,
                        "duplicate #[validatable(default = ...)] attribute",
                    ));
                }
                result = Some(v);
            }
            None => return Err(syn::Error::new_spanned(
                attr,
                "cannot parse #[validatable(..)] attribute; expected #[validatable(default = ...)]",
            )),
        }
    }
    Ok(result)
}

fn generate_struct_field_impl_traits_tokens(
    crate_id: &Path,
    type_id: &Ident,
    family_param: &Ident,
    fields: syn::punctuated::Iter<Field>,
    variant: Option<&Ident>,
) -> Result<ImplTraitsTokens, syn::Error> {
    let mut capture = Vec::new();
    let mut target = Vec::new();
    let mut target_field_type_form = Vec::new();
    let mut target_field_type_plain = Vec::new();
    let mut tmp_id = Vec::new();
    let mut validate_from_asign = Vec::new();
    let mut default_input_asign = Vec::new();
    let mut into_input = Vec::new();
    let mut form_into_input = Vec::new();
    let mut input_into_form = Vec::new();
    let mut named = false;

    for (n, field) in fields.enumerate() {
        let capture_ident = format_ident!("f{}", n);
        let (index, cons_field) = if let Some(ident) = &field.ident {
            named = true;
            capture.push(quote! {#ident: #capture_ident});
            (quote! {#ident}, true)
        } else {
            let index = Index {
                index: n as u32,
                span: Span::call_site(),
            };
            capture.push(quote! {#capture_ident});
            (quote! {#index}, false)
        };
        let cons_field = |c| {
            if cons_field {
                quote! {#index: #c}
            } else {
                quote! {#c}
            }
        };

        let default_value = field_attributes(&field.attrs)?;

        let (
            v_validate_from_asign,
            v_default_input_asign,
            v_into_input,
            v_form_into_input,
            v_input_into_form,
        ) = if use_param_in_type(&field.ty, family_param) {
            let tmp_ident = format_ident!("t{}", n);
            tmp_id.push(quote! {#tmp_ident});

            let access_arg = if variant.is_some() {
                quote! {#capture_ident}
            } else {
                quote! {arg.#index}
            };
            let access_self = if variant.is_some() {
                quote! {#capture_ident}
            } else {
                quote! {self.#index}
            };

            let form_type = family_member_path(crate_id, "Form");
            let plain_type = family_member_path(crate_id, "Plain");
            let field_type_form = replace_family_param(field.ty.clone(), family_param, &form_type);
            let field_type_plain =
                replace_family_param(field.ty.clone(), family_param, &plain_type);

            if use_param_in_type(&field_type_form, family_param)
                || use_param_in_type(&field_type_plain, family_param)
            {
                return Err(syn::Error::new_spanned(
                    &field.ty,
                    format!(
                        "family parameter `{family_param}` is used in an unsupported position; \
                         it can only appear in path types like `Field<{family_param}, ..>`, \
                         not in tuples, arrays, references, function pointers, or qualified paths"
                    ),
                ));
            }

            target.push(access_arg.clone());
            target_field_type_form.push(field_type_form.clone());
            target_field_type_plain.push(field_type_plain.clone());

            let default_value = match default_value {
                Some(v) => {
                    quote! {<#field_type_plain as #crate_id::Validatable<_, #field_type_form>>::into_input(#v)}
                }
                None => {
                    quote! {<#field_type_plain as #crate_id::Validatable<_, #field_type_form>>::default_input()}
                }
            };

            (
                quote! {#tmp_ident},
                default_value,
                quote! {<#field_type_plain as #crate_id::Validatable<_, #field_type_form>>::into_input(#access_self)},
                quote! {<#field_type_plain as #crate_id::Validatable<_, #field_type_form>>::form_into_input(#access_arg)},
                quote! {<#field_type_plain as #crate_id::Validatable<_, #field_type_form>>::input_into_form(#access_arg)},
            )
        } else {
            let (clone_arg, move_arg, move_self) = if variant.is_some() {
                (
                    quote! {#capture_ident.clone()},
                    quote! {#capture_ident},
                    quote! {#capture_ident},
                )
            } else {
                (
                    quote! {arg.#index.clone()},
                    quote! {arg.#index},
                    quote! {self.#index},
                )
            };
            let default_value =
                default_value.unwrap_or(quote! {::core::default::Default::default()});
            (
                clone_arg,
                default_value,
                move_self,
                move_arg.clone(),
                move_arg,
            )
        };

        validate_from_asign.push(cons_field(v_validate_from_asign));
        default_input_asign.push(cons_field(v_default_input_asign));
        into_input.push(cons_field(v_into_input));
        form_into_input.push(cons_field(v_form_into_input));
        input_into_form.push(cons_field(v_input_into_form));
    }

    let cons_struct = |c| match variant {
        None => {
            if named {
                quote! {#type_id{#c}}
            } else {
                quote! {#type_id(#c)}
            }
        }
        Some(variant) => {
            if named {
                quote! {#type_id::#variant{#c}}
            } else {
                quote! {#type_id::#variant(#c)}
            }
        }
    };

    let cons_validate = cons_struct(quote! {#(#validate_from_asign),*});
    let target_ref = if variant.is_some() {
        quote! {}
    } else {
        quote! {&mut}
    };

    Ok(ImplTraitsTokens {
        capture: quote! {#(#capture),*},
        validate_from_function: quote! {
            if let (#(::core::option::Option::Some(#tmp_id)),*) =
                (#(<#target_field_type_plain as #crate_id::Validatable<_, #target_field_type_form>>::validate_from(#target_ref #target)),*) {
                ::core::option::Option::Some(#cons_validate)
            } else {
                ::core::option::Option::None
            }
        },
        default_input_function: cons_struct(quote! {
            #(#default_input_asign),*
        }),
        into_input_function: cons_struct(quote! {#(#into_input),*}),
        form_into_input_function: cons_struct(quote! {#(#form_into_input),*}),
        input_into_form_function: cons_struct(quote! {#(#input_into_form),*}),
    })
}

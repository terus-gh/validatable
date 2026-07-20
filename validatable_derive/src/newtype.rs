use proc_macro::TokenStream;
use quote::{quote, ToTokens};
use syn::{DeriveInput, GenericParam, Path, Type};

pub fn derive_newtype(input: DeriveInput, crate_id: Path, content_type: Type) -> TokenStream {
    let type_id = input.ident;
    let generics = input.generics;
    let input_type = quote! {<#content_type as #crate_id::DefaultInputType>::InputType};
    let where_clause = if let Some(where_clause) = &generics.where_clause {
        quote! {#where_clause ,}
    } else {
        quote! {where}
    };

    let content_type_as_vv = quote! {<#content_type as #crate_id::ValidatableValue<#input_type>>};

    let to_name = |p: &GenericParam| match p {
        GenericParam::Lifetime(l) => l.lifetime.to_token_stream(),
        GenericParam::Type(t) => t.ident.to_token_stream(),
        GenericParam::Const(c) => c.ident.to_token_stream(),
    };
    let generics_param_names = if generics.params.is_empty() {
        quote! {}
    } else {
        let names: Vec<_> = generics.params.iter().map(to_name).collect();
        quote! {<#(#names),*>}
    };

    let impl_block = quote! {
        impl #generics #crate_id::ValidatableValue<#input_type> for #type_id #generics_param_names
        #where_clause
            #content_type: #crate_id::ValidatableValue<#input_type> + #crate_id::DefaultInputType
        {
            fn validate_from(input: &#input_type) -> ::core::result::Result<Self, #crate_id::Message> {
                #content_type_as_vv::validate_from(input).map(#type_id)
            }

            fn default_input() -> #input_type {
                #content_type_as_vv::default_input()
            }

            fn into_input(self) -> #input_type {
                #content_type_as_vv::into_input(self.0)
            }
        }

        impl #generics #crate_id::DefaultInputType for #type_id #generics_param_names
        #where_clause
            #content_type: #crate_id::DefaultInputType
        {
            type InputType = <#content_type as #crate_id::DefaultInputType>::InputType;
            type FormType = <#content_type as #crate_id::DefaultInputType>::FormType;
        }
    };

    TokenStream::from(impl_block)
}

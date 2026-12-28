// SPDX-License-Identifier: GPL-3.0-only

//! The derives of the household's kit. An app does not depend on this crate:
//! `household_widgets::view` re-exports what is here, and the examples that
//! are compiled are there (a derive cannot be used in its own crate).
//!
//! # `Value`
//!
//! A leaf of a view is a value: its data, which the layout hashes, and under
//! which it keeps the leaf's sizes from one layout to the next. So the hash
//! must cover every field, or a size is kept that does not follow the field
//! left out. `#[derive(Value)]` writes that `Hash`:
//!
//! - **Every field is hashed**, in the order written. There is no attribute
//!   to leave one out.
//! - **The bound is on the field's type, not on the type parameter.** The
//!   standard `#[derive(Hash)]` asks `Hash` of every type parameter, used or
//!   not, so a component generic over its message type would need a hashable
//!   message. This derive asks `Hash` of the types of the fields: for a
//!   field `on_press: On<Message>` that is `On<Message>: Hash`, which holds
//!   whatever `Message` is. Written out, for
//!
//!   ```text
//!   #[derive(Value)]
//!   struct Send<Message> {
//!       label: String,
//!       on_press: On<Message>,
//!   }
//!   ```
//!
//!   it is
//!
//!   ```text
//!   impl<Message> Hash for Send<Message>
//!   where
//!       On<Message>: Hash,
//!   {
//!       fn hash<H: Hasher>(&self, state: &mut H) {
//!           Hash::hash(&self.label, state);
//!           Hash::hash(&self.on_press, state);
//!       }
//!   }
//!   ```
//!
//!   A bound is written only for a field whose type names a type parameter;
//!   a field of a type that names none (`String`) is simply hashed.
//! - **A field that is not hashable is refused where it is written**, with
//!   the compiler's own "the trait `Hash` is not implemented" at the
//!   field's type. That is the place to decide what the field means: an
//!   `f32` that is a length is a `LogicalPixels`.
//! - **A component is one struct.** An enum or a union is refused. (A field
//!   may be an enum that derives the standard `Hash`.)
//! - **A type is told from another by where it is written** (its file,
//!   line and column), which is hashed before its fields. Two structs that
//!   one call of one `macro_rules!` macro writes are written in one place,
//!   so they share that and, with equal fields, share their kept sizes:
//!   write such types by hand, or give each a field that differs.

// No panic path in what an app runs: the README's "No panic paths" says the
// rule, and how a module that does not keep it yet says so
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

use proc_macro::TokenStream;
use proc_macro2::{TokenStream as Tokens, TokenTree};
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Index, parse_macro_input, parse_quote_spanned};

/// Makes a struct the value of a leaf: `Hash` over every field, bounded by
/// the fields' types. See the crate's documentation.
#[proc_macro_derive(Value)]
pub fn value(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let Data::Struct(data) = &input.data else {
        return syn::Error::new_spanned(
            &input.ident,
            "`Value` is for a struct: a component is one struct, whose fields are its data",
        )
        .to_compile_error()
        .into();
    };
    let parameters: Vec<String> = input
        .generics
        .type_params()
        .map(|parameter| parameter.ident.to_string())
        .collect();
    let mut generics = input.generics.clone();
    let mut hashes = Vec::new();
    for (index, field) in data.fields.iter().enumerate() {
        let of = &field.ty;
        let read = match &field.ident {
            Some(name) => quote!(self.#name),
            None => {
                let index = Index::from(index);
                quote!(self.#index)
            }
        };
        // Spanned at the field's type, so that a type that is not hashable
        // is reported there.
        hashes.push(quote_spanned! {of.span()=>
            ::core::hash::Hash::hash(&#read, state);
        });
        if names_any(of.to_token_stream(), &parameters) {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote_spanned! {of.span()=> #of: ::core::hash::Hash});
        }
    }
    let name = &input.ident;
    let (for_impl, for_type, bounds) = generics.split_for_impl();
    quote! {
        impl #for_impl ::core::hash::Hash for #name #for_type #bounds {
            fn hash<__H: ::core::hash::Hasher>(&self, state: &mut __H) {
                // Where the type is written. A type's name does not tell
                // two types apart that are written in two blocks of one
                // function, and the layout keeps sizes under the type as
                // well as the value.
                ::core::hash::Hash::hash(
                    &(::core::file!(), ::core::line!(), ::core::column!()),
                    state,
                );
                #(#hashes)*
                // A struct with no field reads nothing.
                let _ = state;
            }
        }
    }
    .into()
}

/// Whether `tokens`, a type as written, names one of `parameters`.
fn names_any(tokens: Tokens, parameters: &[String]) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(name) => parameters.contains(&name.to_string()),
        TokenTree::Group(group) => names_any(group.stream(), parameters),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{parse_macro_input, FnArg, GenericParam, Ident, ItemFn, Pat, Path, ReturnType, Token, Type};

fn snake_to_camel(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut upper_next = false;
    for (idx, ch) in s.chars().enumerate() {
        if ch == '_' {
            if idx > 0 {
                upper_next = true;
            }
        } else if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn last_type_segment(ty: &Type) -> Option<(&syn::PathSegment, String)> {
    if let Type::Path(tp) = ty {
        if let Some(seg) = tp.path.segments.last() {
            return Some((seg, seg.ident.to_string()));
        }
    }
    None
}

fn extract_state_inner(seg: &syn::PathSegment) -> Option<Type> {
    if let syn::PathArguments::AngleBracketed(ab) = &seg.arguments {
        for arg in &ab.args {
            if let syn::GenericArgument::Type(ty) = arg {
                return Some(ty.clone());
            }
        }
    }
    None
}

fn is_result_type(ret: &ReturnType) -> bool {
    match ret {
        ReturnType::Default => false,
        ReturnType::Type(_, ty) => matches!(last_type_segment(ty), Some((_, name)) if name == "Result"),
    }
}

fn is_unit_return(ret: &ReturnType) -> bool {
    match ret {
        ReturnType::Default => true,
        ReturnType::Type(_, ty) => matches!(ty.as_ref(), Type::Tuple(t) if t.elems.is_empty()),
    }
}

#[proc_macro_attribute]
pub fn command(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let func = parse_macro_input!(item as ItemFn);
    let fn_ident = &func.sig.ident;
    let wrapper_ident = format_ident!("__gouri_cmd_{}", fn_ident);
    let is_async = func.sig.asyncness.is_some();

    // Check if function has a Runtime generic parameter (e.g. `<R: tauri::Runtime>`).
    let has_runtime_generic = func.sig.generics.params.iter().any(|p| {
        matches!(p, GenericParam::Type(_))
    });

    let mut prep_stmts = Vec::new();
    let mut call_args = Vec::new();

    for (idx, input) in func.sig.inputs.iter().enumerate() {
        let FnArg::Typed(pat_type) = input else {
            continue;
        };
        let arg_var = format_ident!("__arg_{}", idx);
        let ty = pat_type.ty.as_ref();

        let param_name = match pat_type.pat.as_ref() {
            Pat::Ident(pi) => pi.ident.to_string(),
            _ => format!("arg_{idx}"),
        };
        let clean_name = param_name.trim_start_matches('_').to_string();
        let camel_name = snake_to_camel(&clean_name);

        let seg_info = last_type_segment(ty);
        match seg_info.as_ref().map(|(_, n)| n.as_str()) {
            Some("State") => {
                let inner_ty = extract_state_inner(seg_info.unwrap().0)
                    .expect("State<'_, T> must have an inner type");
                prep_stmts.push(quote! {
                    let #arg_var: ::tauri::State<'_, #inner_ty> =
                        ::tauri::Manager::try_state::<#inner_ty>(&__app)
                            .ok_or_else(|| format!("missing managed state: {}", ::std::any::type_name::<#inner_ty>()))?;
                });
                call_args.push(quote! { #arg_var });
            }
            Some("AppHandle") => {
                call_args.push(quote! { __app.clone() });
            }
            Some("Window") => {
                call_args.push(quote! { __window.clone() });
            }
            Some("WebviewWindow") => {
                call_args.push(quote! { __window.clone() });
            }
            Some("Channel") => {
                prep_stmts.push(quote! {
                    let #arg_var = {
                        let __raw = __args
                            .get(#camel_name)
                            .or_else(|| __args.get(#clean_name))
                            .or_else(|| __args.get(#param_name));
                        let __cid = ::tauri::internal::parse_channel_id(__raw)
                            .ok_or_else(|| format!("missing or invalid channel argument '{}'", #camel_name))?;
                        ::tauri::ipc::Channel::from_id_with_window(__cid, __app.clone(), __window.label())
                    };
                });
                call_args.push(quote! { #arg_var });
            }
            _ => {
                prep_stmts.push(quote! {
                    let #arg_var: #ty = {
                        let __raw = __args
                            .get(#camel_name)
                            .or_else(|| __args.get(#clean_name))
                            .or_else(|| __args.get(#param_name))
                            .cloned()
                            .unwrap_or(::serde_json::Value::Null);
                        ::serde_json::from_value(__raw).map_err(|e| {
                            format!("invalid argument '{}': {}", #camel_name, e)
                        })?
                    };
                });
                call_args.push(quote! { #arg_var });
            }
        }
    }

    let call_expr = if has_runtime_generic {
        quote! { #fn_ident::<::tauri::Wry>(#(#call_args),*) }
    } else {
        quote! { #fn_ident(#(#call_args),*) }
    };

    let invoke_expr = if is_async {
        quote! { #call_expr.await }
    } else {
        quote! { #call_expr }
    };

    let convert_expr = if is_unit_return(&func.sig.output) {
        quote! {
            let _ = #invoke_expr;
            Ok(::serde_json::Value::Null)
        }
    } else if is_result_type(&func.sig.output) {
        quote! {
            match #invoke_expr {
                Ok(__val) => {
                    use ::tauri::internal::IntoGouriValueFallback;
                    (&&::tauri::internal::RespTag(__val)).into_gouri_value()
                }
                Err(__err) => Err(::tauri::internal::format_cmd_error(__err)),
            }
        }
    } else {
        quote! {
            let __val = #invoke_expr;
            use ::tauri::internal::IntoGouriValueFallback;
            (&&::tauri::internal::RespTag(__val)).into_gouri_value()
        }
    };

    let wrapper_vis = match &func.vis {
        syn::Visibility::Inherited => quote! { pub(crate) },
        other => quote! { #other },
    };

    let expanded = quote! {
        #func

        #[doc(hidden)]
        #[allow(non_snake_case, unused_variables, unused_mut, dead_code)]
        #wrapper_vis fn #wrapper_ident(
            __app: ::tauri::AppHandle,
            __window: ::tauri::Window,
            __args: ::serde_json::Value,
        ) -> ::std::pin::Pin<
            ::std::boxed::Box<
                dyn ::std::future::Future<
                    Output = ::std::result::Result<::serde_json::Value, ::std::string::String>
                > + ::std::marker::Send
            >
        > {
            ::std::boxed::Box::pin(async move {
                #(#prep_stmts)*
                #convert_expr
            })
        }
    };

    expanded.into()
}

struct HandlerList {
    paths: Punctuated<Path, Token![,]>,
}

impl Parse for HandlerList {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let paths = Punctuated::parse_terminated(input)?;
        Ok(Self { paths })
    }
}

#[proc_macro]
pub fn generate_handler(input: TokenStream) -> TokenStream {
    let HandlerList { paths } = parse_macro_input!(input as HandlerList);
    let mut arms = Vec::new();
    let mut names = Vec::new();

    for path in paths {
        let Some(last) = path.segments.last() else {
            continue;
        };
        let cmd_name = last.ident.to_string();
        let mut wrapper_path = path.clone();
        if let Some(seg) = wrapper_path.segments.last_mut() {
            seg.ident = Ident::new(&format!("__gouri_cmd_{}", cmd_name), Span::call_site());
        }
        names.push(cmd_name.clone());
        arms.push(quote! {
            #cmd_name => Some(#wrapper_path(app, window, args)),
        });
    }

    let expanded = quote! {
        ::tauri::CommandRegistry::new(
            &[#(#names),*],
            |app: ::tauri::AppHandle, window: ::tauri::Window, cmd: &str, args: ::serde_json::Value| {
                match cmd {
                    #(#arms)*
                    _ => None,
                }
            },
        )
    };

    expanded.into()
}

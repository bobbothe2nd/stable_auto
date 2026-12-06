use proc_macro::{Delimiter, Group, Spacing, Span, TokenStream, TokenTree};

use crate::{ident, punct, stable_auto_path};

pub fn extract_tuple_fields(
    fields: TokenStream,
) -> Result<Vec<TokenStream>, TokenStream> {
    let mut tokens = fields.into_iter().peekable();
    let mut types = Vec::new();

    while tokens.peek().is_some() {
        skip_visibility(&mut tokens);

        let ty = extract_field_type(&mut tokens)?;
        types.push(ty);

        if matches!(
            tokens.peek(),
            Some(TokenTree::Punct(punct)) if *punct == ','
        ) {
            tokens.next();
        } else {
            break;
        }
    }

    Ok(types)
}

pub fn extract_named_fields(
    fields: TokenStream,
) -> Result<Vec<TokenStream>, TokenStream> {
    let mut tokens = fields.into_iter().peekable();
    let mut types = Vec::new();

    while tokens.peek().is_some() {
        skip_visibility(&mut tokens);

        loop {
            let Some(token) = tokens.next() else {
                return Err(error!(
                    Span::call_site(),
                    "expected `:` after field"
                ));
            };

            if let TokenTree::Punct(punct) = &token {
                if *punct == ':' {
                    break;
                }
            }
        }

        types.push(extract_field_type(&mut tokens)?);

        if matches!(
            tokens.peek(),
            Some(TokenTree::Punct(punct)) if *punct == ','
        ) {
            tokens.next();
        } else {
            break;
        }
    }

    Ok(types)
}

pub fn skip_visibility<I>(tokens: &mut std::iter::Peekable<I>)
where
    I: Iterator<Item = TokenTree>,
{
    if matches!(
        tokens.peek(),
        Some(TokenTree::Ident(ident)) if ident.to_string() == "pub"
    ) {
        tokens.next();

        if matches!(
            tokens.peek(),
            Some(TokenTree::Group(group))
                if group.delimiter() == Delimiter::Parenthesis
        ) {
            tokens.next();
        }
    }
}

pub fn extract_field_type<I>(
    tokens: &mut std::iter::Peekable<I>,
) -> Result<TokenStream, TokenStream>
where
    I: Iterator<Item = TokenTree>,
{
    let mut ty = TokenStream::new();
    let mut depth = 0usize;
    let mut arrow = false;

    while let Some(token) = tokens.peek() {
        match token {
            TokenTree::Punct(punct) if *punct == '<' => {
                depth += 1;
            }

            TokenTree::Punct(punct) if *punct == '>' && depth > 0 => {
                if !arrow {
                    depth -= 1;
                }
                arrow = false;
            }

            TokenTree::Punct(punct) if *punct == '-' => {
                arrow = true;
            }

            TokenTree::Punct(punct) if *punct == ',' && depth == 0 => {
                break;
            }

            _ => {}
        }

        ty.extend([tokens.next().unwrap()]);
    }

    Ok(ty)
}

pub fn extract_enum_types(
    body: TokenStream,
    repr: Option<TokenStream>,
) -> Result<Vec<TokenStream>, TokenStream> {
    if let Some(repr) = repr {
        let mut repr_ty = stable_auto_path("Repr");
        repr_ty.extend([
            punct('<', Spacing::Alone),
            TokenTree::Group(Group::new(Delimiter::None, repr)),
            punct('>', Spacing::Alone),
        ]);
        return Ok(vec![repr_ty]);
    }

    let mut dscr = TokenStream::new();
    dscr.extend([
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        ident("core", Span::call_site()),
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        ident("mem", Span::call_site()),
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        ident("Discriminant", Span::call_site()),
        punct('<', Spacing::Alone),
        ident("Self", Span::call_site()),
        punct('>', Spacing::Alone),
    ]);

    let mut types = vec![dscr];

    let mut tokens = body.into_iter().peekable();

    while tokens.peek().is_some() {
        let Some(TokenTree::Ident(_)) = tokens.next() else {
            return Err(error!(Span::call_site(), "expected enum variant"));
        };

        match tokens.peek() {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => {
                let group = match tokens.next().unwrap() {
                    TokenTree::Group(group) => group,
                    _ => unreachable!(),
                };

                types.extend(extract_tuple_fields(group.stream())?);
            }

            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                let group = match tokens.next().unwrap() {
                    TokenTree::Group(group) => group,
                    _ => unreachable!(),
                };

                types.extend(extract_named_fields(group.stream())?);
            }

            _ => {}
        }

        if matches!(
            tokens.peek(),
            Some(TokenTree::Punct(punct)) if *punct == ','
        ) {
            tokens.next();
        }
    }

    Ok(types)
}

pub fn extract_repr(
    tokens: &mut std::iter::Peekable<impl Iterator<Item = TokenTree>>,
) -> Option<TokenStream> {
    while matches!(tokens.peek(), Some(TokenTree::Punct(p)) if p.as_char() == '#') {
        tokens.next();

        let Some(TokenTree::Group(attribute)) = tokens.next() else {
            continue;
        };

        if attribute.delimiter() != Delimiter::Bracket {
            continue;
        }

        let mut attr = attribute.stream().into_iter();

        let Some(TokenTree::Ident(name)) = attr.next() else {
            continue;
        };

        if name.to_string() != "repr" {
            continue;
        }

        let Some(TokenTree::Group(repr)) = attr.next() else {
            continue;
        };

        if repr.delimiter() != Delimiter::Parenthesis {
            continue;
        }

        for token in repr.stream() {
            if let TokenTree::Ident(ident) = token {
                if is_integer_repr(&ident.to_string()) {
                    return Some(TokenStream::from(TokenTree::Ident(ident)));
                }
            }
        }
    }

    None
}

fn is_integer_repr(name: &str) -> bool {
    matches!(
        name,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
    )
}

pub fn take_attributes(
    tokens: &mut std::iter::Peekable<impl Iterator<Item = TokenTree>>,
) -> Result<TokenStream, TokenStream> {
    let mut attributes = TokenStream::new();

    while matches!(tokens.peek(), Some(TokenTree::Punct(punct)) if *punct == '#') {
        let hash = tokens.next().unwrap();

        let Some(TokenTree::Group(group)) = tokens.next() else {
            return Err(error!(hash.span(), "expected attribute after `#`"));
        };

        if group.delimiter() != Delimiter::Bracket {
            return Err(error!(group.span(), "expected bracket-delimited attribute"));
        }

        attributes.extend([hash, TokenTree::Group(group)]);
    }

    Ok(attributes)
}

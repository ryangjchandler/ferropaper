use std::path::Path;

use oxc::allocator::Allocator;
use oxc::ast::ast::{Expression, ObjectPropertyKind, Statement, UnaryOperator};
use oxc::codegen::{Codegen, CodegenOptions};
use oxc::diagnostics::OxcDiagnostic;
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::{GetSpan, SourceType};
use oxc::transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};
use oxc_sourcemap::SourceMap;
use serde_json::Value;

/// A plugin as plain JavaScript, with a map back to the file it came from.
pub struct Compiled {
    pub code: String,
    map: Option<SourceMap<'static>>,
}

impl Compiled {
    /// Find where a one-based position in the compiled code was written.
    pub fn original_position(&self, line: u32, column: u32) -> Option<(u32, u32)> {
        let map = self.map.as_ref()?;
        let table = map.generate_lookup_table();
        let token = map.lookup_token_approx(&table, line.checked_sub(1)?, column.checked_sub(1)?)?;

        Some((token.get_src_line() + 1, token.get_src_col() + 1))
    }
}

/// Turn JSX and TypeScript into JavaScript that calls `h`.
pub fn compile(filename: &str, source: &str) -> Result<Compiled, String> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(filename).map_err(|error| error.to_string())?;
    let describe = |error: &OxcDiagnostic| describe(filename, source, error);

    let parsed = Parser::new(&allocator, source, source_type).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(describe(error));
    }

    let mut program = parsed.program;
    let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();
    let options = TransformOptions {
        jsx: JsxOptions {
            runtime: JsxRuntime::Classic,
            pragma: Some("h".into()),
            pragma_frag: Some("Fragment".into()),
            ..JsxOptions::enable()
        },
        ..TransformOptions::default()
    };
    let transformed =
        Transformer::new(&allocator, Path::new(filename), &options).build_with_scoping(scoping, &mut program);
    if let Some(error) = transformed.diagnostics.first() {
        return Err(describe(error));
    }

    let output = Codegen::new()
        .with_options(CodegenOptions {
            source_map_path: Some(filename.into()),
            ..CodegenOptions::default()
        })
        .build(&program);

    Ok(Compiled {
        code: output.code,
        map: output.map.map(SourceMap::into_owned),
    })
}

/// Read one property of a plugin's default export from its source code, without running any of it.
pub fn declared_value(filename: &str, source: &str, name: &str) -> Result<Option<Value>, String> {
    let allocator = Allocator::default();
    let properties = properties(&allocator, filename, source)?;
    // Like JavaScript, go by the last one with this name...
    let property = properties.iter().rfind(|property| is_named(property, name));

    property
        .map(|property| {
            let value = match property {
                ObjectPropertyKind::ObjectProperty(property) => literal(&property.value),
                other => Err(other.span().start),
            };

            value.map_err(|offset| {
                let (line, column) = position(source, offset).unwrap_or_default();

                format!("{filename}:{line}:{column}: Write `{name}` out in full, using only text, numbers, true, false, lists and objects")
            })
        })
        .transpose()
}

/// Whether a plugin's default export has a property or method with this name.
pub fn declares(filename: &str, source: &str, name: &str) -> bool {
    let allocator = Allocator::default();

    properties(&allocator, filename, source)
        .is_ok_and(|properties| properties.iter().any(|property| is_named(property, name)))
}

/// What's in the object that a plugin exports, whether or not it's passed through `definePlugin`.
fn properties<'a>(
    allocator: &'a Allocator,
    filename: &str,
    source: &'a str,
) -> Result<oxc::allocator::Vec<'a, ObjectPropertyKind<'a>>, String> {
    let source_type = SourceType::from_path(filename).map_err(|error| error.to_string())?;
    let parsed = Parser::new(allocator, source, source_type).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(describe(filename, source, error));
    }

    let mut exported = parsed.program.body.into_iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => export.unbox().declaration.try_into().ok(),
        _ => None,
    });
    loop {
        exported = match exported.map(Expression::into_inner_expression) {
            Some(Expression::ObjectExpression(object)) => return Ok(object.unbox().properties),
            Some(Expression::CallExpression(call)) if call.callee.is_specific_id("definePlugin") => call
                .unbox()
                .arguments
                .into_iter()
                .next()
                .and_then(|argument| argument.try_into().ok()),
            _ => {
                return Err(format!(
                    "{filename}: Export the plugin with `export default definePlugin({{ ... }})`"
                ));
            }
        };
    }
}

fn is_named(property: &ObjectPropertyKind, name: &str) -> bool {
    match property {
        ObjectPropertyKind::ObjectProperty(property) => property.key.is_specific_static_name(name),
        ObjectPropertyKind::MethodProperty(method) => method.key.is_specific_static_name(name),
        ObjectPropertyKind::SpreadProperty(_) => false,
    }
}

/// Turn text, numbers, lists and objects into JSON, or return where something else is.
fn literal(value: &Expression) -> Result<Value, u32> {
    match value.get_inner_expression() {
        Expression::StringLiteral(text) => text.value.as_str().map(Value::from).ok_or(text.span.start),
        Expression::NumericLiteral(number) => Ok(number.value.into()),
        Expression::BooleanLiteral(boolean) => Ok(boolean.value.into()),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            match unary.argument.get_inner_expression() {
                Expression::NumericLiteral(number) => Ok((-number.value).into()),
                other => Err(other.span().start),
            }
        }
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .map(|element| literal(element.as_expression().ok_or(element.span().start)?))
            .collect(),
        Expression::ObjectExpression(object) => object
            .properties
            .iter()
            .map(|property| {
                let start = property.span().start;
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return Err(start);
                };
                let name = property.key.static_name().ok_or(start)?;

                Ok((name.as_str().ok_or(start)?.to_owned(), literal(&property.value)?))
            })
            .collect(),
        other => Err(other.span().start),
    }
}

fn describe(filename: &str, source: &str, error: &OxcDiagnostic) -> String {
    let label = error.labels.first();

    match label.and_then(|label| position(source, label.offset())) {
        Some((line, column)) => format!("{filename}:{line}:{column}: {}", error.message),
        None => format!("{filename}: {}", error.message),
    }
}

/// The one-based line and column of a byte offset.
fn position(source: &str, offset: u32) -> Option<(usize, usize)> {
    let before = source.get(..offset as usize)?;

    Some((
        before.matches('\n').count() + 1,
        before.chars().rev().take_while(|&c| c != '\n').count() + 1,
    ))
}

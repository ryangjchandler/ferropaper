use std::path::Path;

use oxc::allocator::Allocator;
use oxc::ast::ast::{Declaration, Expression, ObjectPropertyKind, Statement, UnaryOperator};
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

/// Read the value of an exported `const` from a plugin's source code, without running any of it.
pub fn exported_value(filename: &str, source: &str, name: &str) -> Result<Option<Value>, String> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(filename).map_err(|error| error.to_string())?;
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(describe(filename, source, error));
    }

    let value = parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(variables) => Some(&variables.declarations),
                _ => None,
            },
            _ => None,
        })
        .flatten()
        .find(|variable| variable.id.get_identifier_name().is_some_and(|id| id.as_str() == name))
        .and_then(|variable| variable.init.as_ref());

    value
        .map(|value| {
            literal(value).map_err(|offset| {
                let (line, column) = position(source, offset).unwrap_or_default();

                format!("{filename}:{line}:{column}: Write `{name}` out in full, using only text, numbers, true, false, lists and objects")
            })
        })
        .transpose()
}

/// Whether a plugin's source code declares an export with this name.
pub fn exports(filename: &str, source: &str, name: &str) -> bool {
    let allocator = Allocator::default();
    let Ok(source_type) = SourceType::from_path(filename) else {
        return false;
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();

    parsed.program.body.iter().any(|statement| {
        let Statement::ExportDeclaration(export) = statement else {
            return false;
        };

        match &export.declaration {
            Declaration::FunctionDeclaration(function) => function.name().is_some_and(|id| id.as_str() == name),
            Declaration::VariableDeclaration(variables) => variables
                .declarations
                .iter()
                .any(|variable| variable.id.get_identifier_name().is_some_and(|id| id.as_str() == name)),
            _ => false,
        }
    })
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

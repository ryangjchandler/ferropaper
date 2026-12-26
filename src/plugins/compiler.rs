use std::path::Path;

use oxc::allocator::Allocator;
use oxc::codegen::{Codegen, CodegenOptions};
use oxc::diagnostics::OxcDiagnostic;
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::SourceType;
use oxc::transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};
use oxc_sourcemap::SourceMap;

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

fn describe(filename: &str, source: &str, error: &OxcDiagnostic) -> String {
    let Some(before) = error
        .labels
        .first()
        .and_then(|label| source.get(..label.offset() as usize))
    else {
        return format!("{filename}: {}", error.message);
    };
    let line = before.matches('\n').count() + 1;
    let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;

    format!("{filename}:{line}:{column}: {}", error.message)
}

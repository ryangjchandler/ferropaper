use std::collections::HashSet;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    BindingIdentifier, IdentifierName, IdentifierReference, JSXAttributeName, JSXElementName, LabelIdentifier,
};
use oxc::ast_visit::Visit;
use oxc::parser::config::TokensParserConfig;
use oxc::parser::{Kind, Parser};
use oxc::span::{GetSpan, SourceType, Span};
use serde::Serialize;

/// Part of a line of code. A line's parts always add up to exactly that line.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    /// How to color it, if it stands out.
    pub kind: Option<&'static str>,
    pub text: String,
}

/// Split each line of a plugin's source code into parts to color.
pub fn highlight(filename: &str, source: &str) -> Vec<Vec<Part>> {
    let mut spans = spans(filename, source);
    spans.sort_by_key(|(span, _)| span.start);
    let mut spans = spans.into_iter().peekable();
    let mut start = 0;

    source
        .split_inclusive('\n')
        .map(|line| {
            let end = start + line.trim_end_matches(['\r', '\n']).len();
            let mut parts = Vec::new();
            let mut push = |kind, from: usize, to: usize| {
                if from < to {
                    parts.push(Part {
                        kind,
                        text: source[from..to].to_owned(),
                    });
                }
            };
            let mut position = start;

            while let Some(&(span, kind)) = spans.peek().filter(|(span, _)| (span.start as usize) < end) {
                let from = (span.start as usize).max(position);
                let to = (span.end as usize).clamp(from, end);
                push(None, position, from);
                push(Some(kind), from, to);
                position = to;

                // Comments and templates can carry on over the next line...
                if span.end as usize > end {
                    break;
                }
                spans.next();
            }
            push(None, position, end);
            start += line.len();

            parts
        })
        .collect()
}

/// Everything to color, or nothing if the code can't be read.
fn spans(filename: &str, source: &str) -> Vec<(Span, &'static str)> {
    let allocator = Allocator::default();
    let Ok(source_type) = SourceType::from_path(filename) else {
        return Vec::new();
    };
    let parsed = Parser::new(&allocator, source, source_type)
        .with_config(TokensParserConfig)
        .parse();

    let mut names = Names::default();
    names.visit_program(&parsed.program);

    let tokens = parsed
        .tokens
        .iter()
        .filter(|token| !names.starts.contains(&token.start()))
        .filter_map(|token| Some((token.span(), describe(token.kind())?)));
    let comments = parsed.program.comments.iter().map(|comment| (comment.span, "comment"));

    tokens.chain(comments).chain(names.jsx).collect()
}

fn describe(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Str
        | Kind::RegExp
        | Kind::NoSubstitutionTemplate
        | Kind::TemplateHead
        | Kind::TemplateMiddle
        | Kind::TemplateTail => Some("string"),
        kind if kind.is_number() => Some("number"),
        kind if kind.is_any_keyword() => Some("keyword"),
        _ => None,
    }
}

/// Where names start, because many keywords are also allowed as names, such as `default` in `{ default: 1 }`.
#[derive(Default)]
struct Names {
    starts: HashSet<u32>,
    jsx: Vec<(Span, &'static str)>,
}

impl<'a> Visit<'a> for Names {
    fn visit_identifier_name(&mut self, name: &IdentifierName<'a>) {
        self.starts.insert(name.span.start);
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        self.starts.insert(name.span.start);
    }

    fn visit_binding_identifier(&mut self, name: &BindingIdentifier<'a>) {
        self.starts.insert(name.span.start);
    }

    fn visit_label_identifier(&mut self, name: &LabelIdentifier<'a>) {
        self.starts.insert(name.span.start);
    }

    fn visit_jsx_element_name(&mut self, name: &JSXElementName<'a>) {
        self.starts.insert(name.span().start);
        self.jsx.push((name.span(), "tag"));
    }

    fn visit_jsx_attribute_name(&mut self, name: &JSXAttributeName<'a>) {
        self.starts.insert(name.span().start);
        self.jsx.push((name.span(), "attribute"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(source: &str) -> Vec<Vec<(&'static str, String)>> {
        highlight("plugin.tsx", source)
            .into_iter()
            .map(|line| {
                line.into_iter()
                    .filter_map(|part| Some((part.kind?, part.text)))
                    .collect()
            })
            .collect()
    }

    fn check(source: &str, expected: &[&[(&str, &str)]]) {
        let lines = lines(source);
        let lines: Vec<Vec<(&str, &str)>> = lines
            .iter()
            .map(|line| line.iter().map(|(kind, text)| (*kind, text.as_str())).collect())
            .collect();

        assert_eq!(lines, expected, "{source}");
    }

    #[test]
    fn keywords_are_told_apart_from_names() {
        check(
            "const a = { default: 1, type: 'é' }; a.default; let type: string;",
            &[&[
                ("keyword", "const"),
                ("number", "1"),
                ("string", "'é'"),
                ("keyword", "let"),
                ("keyword", "string"),
            ]],
        );
        check(
            "const a = <Text size={20} data-is=\"x\">if 20 // no</Text>;",
            &[&[
                ("keyword", "const"),
                ("tag", "Text"),
                ("attribute", "size"),
                ("number", "20"),
                ("attribute", "data-is"),
                ("string", "\"x\""),
                ("tag", "Text"),
            ]],
        );
    }

    #[test]
    fn colors_carry_on_over_lines() {
        check(
            "/* a\r\n\r\n if */ 1;\n`b\n${2} c\nd`;",
            &[
                &[("comment", "/* a")],
                &[],
                &[("comment", " if */"), ("number", "1")],
                &[("string", "`b")],
                &[("string", "${"), ("number", "2"), ("string", "} c")],
                &[("string", "d`")],
            ],
        );
    }

    #[test]
    fn no_code_is_lost() {
        for source in [
            "",
            "\n\n",
            "// é\r\n\texport const a = 1; // b",
            "broken = (",
            "<A./* c\n */B />;",
        ] {
            let text: Vec<String> = highlight("plugin.tsx", source)
                .iter()
                .map(|line| line.iter().map(|part| part.text.as_str()).collect())
                .collect();

            assert_eq!(text, source.lines().collect::<Vec<_>>(), "{source}");
        }
    }
}

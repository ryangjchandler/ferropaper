use std::collections::HashMap;
use std::fmt::Write;

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use taffy::Point;
use taffy::prelude::*;

use crate::screen;

/// What a plugin returned: text, or an element with children.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Node {
    Text(String),
    Element {
        #[serde(rename = "type")]
        name: String,
        props: Map<String, Value>,
        children: Vec<Node>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
enum Length {
    Pixels(f32),
    #[serde(deserialize_with = "percentage")]
    Percent(f32),
}

fn percentage<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let text = String::deserialize(deserializer)?;

    text.strip_suffix('%')
        .and_then(|number| number.parse().ok())
        .ok_or_else(|| serde::de::Error::custom("expected a percentage"))
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Color {
    #[default]
    Black,
    White,
}

impl Color {
    fn name(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::White => "white",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Font {
    #[default]
    Sans,
    Serif,
    Pixel,
}

impl Font {
    fn attributes(self) -> &'static str {
        match self {
            Self::Sans => r#"font-family="Inter" font-weight="500""#,
            Self::Serif => r#"font-family="Instrument Serif""#,
            Self::Pixel => r#"font-family="Tiny5""#,
        }
    }
}

// Plugins see these props through the types in plugins/ferropaper.d.ts, so change both together.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct BoxProps {
    width: Option<Length>,
    height: Option<Length>,
    grow: Option<f32>,
    padding: f32,
    gap: f32,
    align: Option<Align>,
    justify: Justify,
    background: Option<Color>,
    border: f32,
}

#[derive(Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct TextProps {
    width: Option<Length>,
    grow: Option<f32>,
    font: Font,
    size: f32,
    line_height: f32,
    align: Align,
    color: Color,
}

impl Default for TextProps {
    fn default() -> Self {
        Self {
            width: None,
            grow: None,
            font: Font::default(),
            size: 16.0,
            line_height: 1.25,
            align: Align::default(),
            color: Color::default(),
        }
    }
}

/// What to draw in the space that layout gives a node.
enum Content {
    Box { background: Option<Color>, border: f32 },
    Text { words: String, props: TextProps },
    Svg { attributes: String, children: String },
}

/// Turn what a plugin returned into SVG elements that fill a width and height.
pub fn to_svg(nodes: &[Node], width: u32, height: u32) -> Result<String, String> {
    match nodes {
        [] => Err("`render` returned nothing to draw".to_owned()),
        [node @ Node::Element { name, .. }] if is_component(name) => Layout::new().draw(node, width, height),
        nodes => nodes.iter().map(svg).collect(),
    }
}

fn is_component(name: &str) -> bool {
    matches!(name, "Row" | "Column" | "Text")
}

struct Layout {
    tree: TaffyTree<Content>,
    text: TextMeasurer,
}

impl Layout {
    fn new() -> Self {
        Self {
            tree: TaffyTree::new(),
            text: TextMeasurer::default(),
        }
    }

    fn draw(mut self, node: &Node, width: u32, height: u32) -> Result<String, String> {
        let root = self.add(node)?;

        // The outermost component fills its part of the screen...
        let mut style = self.tree.style(root).map_err(|error| error.to_string())?.clone();
        style.size = Size {
            width: length(width as f32),
            height: length(height as f32),
        };
        self.tree.set_style(root, style).map_err(|error| error.to_string())?;

        let Self { tree, text } = &mut self;
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |inputs, _, content, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| match content {
                    Some(Content::Text { words, props }) => {
                        let limit = known.width.unwrap_or(match available.width {
                            AvailableSpace::Definite(width) => width,
                            AvailableSpace::MinContent => 0.0,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        });
                        let lines = text.wrap(words, props, limit);
                        let widest = lines.iter().map(|(_, width)| *width).fold(0.0, f32::max);

                        Size {
                            width: known.width.unwrap_or(widest.ceil()),
                            height: known.height.unwrap_or(lines.len() as f32 * line_height(props)),
                        }
                    }
                    _ => known.unwrap_or(Size::ZERO),
                },
            )
        })
        .map_err(|error| error.to_string())?;

        let mut output = String::new();
        self.paint(root, Point::ZERO, &mut output)?;

        Ok(output)
    }

    fn add(&mut self, node: &Node) -> Result<NodeId, String> {
        let Node::Element { name, props, children } = node else {
            return Err("Put text inside <Text>".to_owned());
        };

        match name.as_str() {
            "Row" | "Column" => {
                let props: BoxProps = parse(name, props)?;
                let children = children
                    .iter()
                    .map(|child| self.add(child))
                    .collect::<Result<Vec<_>, _>>()?;
                let style = box_style(&props, name == "Row");
                let id = self
                    .tree
                    .new_with_children(style, &children)
                    .map_err(|error| error.to_string())?;
                let content = Content::Box {
                    background: props.background,
                    border: props.border,
                };
                self.tree
                    .set_node_context(id, Some(content))
                    .map_err(|error| error.to_string())?;

                Ok(id)
            }
            "Text" => {
                let props: TextProps = parse(name, props)?;
                let words = children
                    .iter()
                    .map(|child| match child {
                        Node::Text(text) => Ok(text.as_str()),
                        Node::Element { name, .. } => Err(format!("<Text> can only hold text, not <{name}>")),
                    })
                    .collect::<Result<String, _>>()?;
                let style = Style {
                    size: Size {
                        width: dimension(props.width),
                        height: auto(),
                    },
                    ..grown(props.grow)
                };

                self.leaf(style, Content::Text { words, props })
            }
            "svg" => {
                let side = |side: &str| {
                    props
                        .get(side)
                        .and_then(|value| value.as_f64().or_else(|| value.as_str()?.parse().ok()))
                        .map(|pixels| pixels as f32)
                        .ok_or_else(|| format!("<svg> needs a `{side}` in pixels"))
                };
                let style = Style {
                    size: Size {
                        width: length(side("width")?),
                        height: length(side("height")?),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                };
                let content = Content::Svg {
                    attributes: attributes(props)?,
                    children: children.iter().map(svg).collect::<Result<_, _>>()?,
                };

                self.leaf(style, content)
            }
            name => Err(format!("Put <{name}> inside <svg> to use it in a layout")),
        }
    }

    fn leaf(&mut self, style: Style, content: Content) -> Result<NodeId, String> {
        self.tree
            .new_leaf_with_context(style, content)
            .map_err(|error| error.to_string())
    }

    fn paint(&mut self, id: NodeId, parent: Point<f32>, output: &mut String) -> Result<(), String> {
        let layout = *self.tree.layout(id).map_err(|error| error.to_string())?;
        let (x, y) = (parent.x + layout.location.x, parent.y + layout.location.y);
        let Size { width, height } = layout.size;

        match self.tree.get_node_context(id) {
            Some(Content::Box { background, border }) => {
                if let Some(color) = background {
                    *output += &rectangle(x, y, width, height, color.name());
                }
                if *border > 0.0 {
                    for (x, y, width, height) in [
                        (x, y, width, *border),
                        (x, y + height - border, width, *border),
                        (x, y, *border, height),
                        (x + width - border, y, *border, height),
                    ] {
                        *output += &rectangle(x, y, width, height, "black");
                    }
                }
            }
            Some(Content::Text { words, props }) => {
                let (ascent, descent) = screen::font_height(props.font.attributes(), props.size);
                let leading = (line_height(props) - ascent - descent) / 2.0;

                for (index, (line, line_width)) in self.text.wrap(words, props, width).iter().enumerate() {
                    let space = width - line_width;
                    let indent = match props.align {
                        Align::Start | Align::Stretch => 0.0,
                        Align::Center => space / 2.0,
                        Align::End => space,
                    };
                    let baseline = y + index as f32 * line_height(props) + leading + ascent;

                    // Whole pixels keep every copy of a letter the same shape...
                    write!(
                        output,
                        r#"<text x="{}" y="{}" {} font-size="{}" fill="{}">{}</text>"#,
                        (x + indent).round(),
                        baseline.round(),
                        props.font.attributes(),
                        props.size,
                        props.color.name(),
                        escape(line),
                    )
                    .expect("writing to a string never fails");
                }
            }
            Some(Content::Svg { attributes, children }) => {
                *output += &format!(r#"<g transform="translate({x} {y})"><svg{attributes}>{children}</svg></g>"#);
            }
            None => {}
        }

        for child in self.tree.children(id).map_err(|error| error.to_string())? {
            self.paint(child, Point { x, y }, output)?;
        }

        Ok(())
    }
}

#[derive(Default)]
struct TextMeasurer {
    widths: HashMap<String, f32>,
}

impl TextMeasurer {
    /// Break text into lines no wider than a limit, with the width of each. A long word gets a line to itself.
    fn wrap(&mut self, text: &str, props: &TextProps, limit: f32) -> Vec<(String, f32)> {
        let mut lines = Vec::new();

        for paragraph in text.split('\n') {
            let mut line = String::new();
            let mut width = 0.0;

            for word in paragraph.split_whitespace() {
                let longer = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                let longer_width = self.width(&longer, props);

                // Layout rounds widths to whole pixels, so allow for that...
                if !line.is_empty() && longer_width > limit + 1.0 {
                    lines.push((line, width));
                    line = word.to_owned();
                    width = self.width(word, props);
                } else {
                    line = longer;
                    width = longer_width;
                }
            }

            lines.push((line, width));
        }

        lines
    }

    fn width(&mut self, text: &str, props: &TextProps) -> f32 {
        let font = props.font.attributes();

        *self
            .widths
            .entry(format!("{font} {} {text}", props.size))
            .or_insert_with(|| screen::text_width(font, props.size, &escape(text)))
    }
}

fn line_height(props: &TextProps) -> f32 {
    (props.size * props.line_height).round()
}

fn box_style(props: &BoxProps, is_row: bool) -> Style {
    Style {
        flex_direction: if is_row {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        size: Size {
            width: dimension(props.width),
            height: dimension(props.height),
        },
        padding: Rect::length(props.padding),
        border: Rect::length(props.border),
        gap: Size::length(props.gap),
        align_items: match props.align.unwrap_or(Align::Stretch) {
            Align::Start => AlignItems::START,
            Align::Center => AlignItems::CENTER,
            Align::End => AlignItems::END,
            Align::Stretch => AlignItems::STRETCH,
        },
        justify_content: match props.justify {
            Justify::Start => JustifyContent::START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::END,
            Justify::Between => JustifyContent::SPACE_BETWEEN,
        },
        ..grown(props.grow)
    }
}

/// Components that grow share space in proportion, whatever they hold.
fn grown(grow: Option<f32>) -> Style {
    Style {
        display: Display::Flex,
        flex_grow: grow.unwrap_or(0.0),
        flex_basis: if grow.is_some() { length(0.0) } else { auto() },
        ..Style::default()
    }
}

fn dimension(length: Option<Length>) -> Dimension {
    match length {
        Some(Length::Pixels(pixels)) => taffy::prelude::length(pixels),
        Some(Length::Percent(number)) => percent(number / 100.0),
        None => auto(),
    }
}

fn rectangle(x: f32, y: f32, width: f32, height: f32, fill: &str) -> String {
    format!(r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" fill="{fill}"/>"#)
}

fn parse<T: DeserializeOwned>(name: &str, props: &Map<String, Value>) -> Result<T, String> {
    let mut props = props.clone();
    props.remove("key");
    props.retain(|_, value| !value.is_null());

    for (prop, value) in &props {
        // Check one at a time, because the error for a wrong value doesn't say which prop it was...
        if let Err(error) = serde_json::from_value::<T>(Value::Object(Map::from_iter([(prop.clone(), value.clone())])))
        {
            return Err(format!("<{name}> has an invalid `{prop}`: {error}"));
        }
    }

    serde_json::from_value(Value::Object(props)).map_err(|error| format!("<{name}>: {error}"))
}

/// Write SVG elements out as they are.
fn svg(node: &Node) -> Result<String, String> {
    match node {
        Node::Text(text) => Ok(escape(text)),
        Node::Element { name, .. } if is_component(name) => Err(format!("<{name}> can't go inside SVG elements")),
        Node::Element { name, props, children } => {
            let children: String = children.iter().map(svg).collect::<Result<_, _>>()?;

            Ok(format!("<{name}{}>{children}</{name}>", attributes(props)?))
        }
    }
}

fn attributes(props: &Map<String, Value>) -> Result<String, String> {
    props
        .iter()
        .filter(|(name, value)| *name != "key" && !matches!(value, Value::Null | Value::Bool(false)))
        .map(|(name, value)| match value {
            Value::String(text) => Ok(format!(r#" {name}="{}""#, escape(text))),
            Value::Number(number) => Ok(format!(r#" {name}="{number}""#)),
            _ => Err(format!("The `{name}` attribute must be text or a number")),
        })
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

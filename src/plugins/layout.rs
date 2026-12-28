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

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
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

/// How large text is: what it's for, or an exact number of pixels.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(
    untagged,
    expecting = "expected display, title, heading, body, detail or a number of pixels"
)]
enum TextSize {
    Role(Role),
    Pixels(f32),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Role {
    /// As large as the space allows.
    Display,
    Title,
    Heading,
    #[default]
    Body,
    Detail,
}

/// The smallest text that's readable on a TRMNL OG, in pixels.
const SMALLEST: f32 = 11.0;
const SMALLEST_PIXEL_FONT: f32 = 8.0;
const LARGEST_DISPLAY: f32 = 300.0;
const SMALLEST_DISPLAY: f32 = 16.0;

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

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct TextProps {
    width: Option<Length>,
    grow: Option<f32>,
    font: Option<Font>,
    size: Option<TextSize>,
    line_height: Option<f32>,
    align: Align,
    color: Color,
    strike: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct FrameProps {
    title: String,
    note: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ListProps {
    more: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ChartProps {
    values: Vec<f32>,
}

/// How to write some text, once its role has become a size.
#[derive(Clone, Debug)]
struct TextStyle {
    font: Font,
    /// In pixels.
    size: f32,
    /// A multiple of `size`.
    line_height: f32,
    align: Align,
    color: Color,
    strike: bool,
    /// What it's for, unless the plugin chose the size.
    role: Option<Role>,
    max_lines: usize,
    /// Leave it out when there isn't room for all of it.
    is_optional: bool,
}

impl TextStyle {
    fn new(props: &TextProps, space: Space) -> Self {
        let role = match props.size {
            Some(TextSize::Pixels(_)) => None,
            Some(TextSize::Role(role)) => Some(role),
            None => Some(Role::default()),
        };
        let font = props.font.unwrap_or(match role {
            Some(Role::Display | Role::Title) => Font::Serif,
            _ => Font::Sans,
        });
        let smallest = if font == Font::Pixel {
            SMALLEST_PIXEL_FONT
        } else {
            SMALLEST
        };
        let (size, line_height, max_lines) = match (role, props.size) {
            (None, Some(TextSize::Pixels(size))) => (size.max(smallest), 1.25, usize::MAX),
            (Some(Role::Display), _) => (LARGEST_DISPLAY, 1.1, usize::MAX),
            (Some(Role::Title), _) => (if space.is_tall() { 40.0 } else { 32.0 }, 1.0, 2),
            (Some(Role::Heading), _) => (
                if space.is_whole() {
                    28.0
                } else if space.is_tall() {
                    24.0
                } else {
                    20.0
                },
                1.15,
                2,
            ),
            (Some(Role::Detail), _) => (13.0, 1.25, 1),
            _ => (if space.is_whole() { 18.0 } else { 16.0 }, 1.25, usize::MAX),
        };
        let size = match (font, role) {
            // This font is only sharp at these sizes...
            (Font::Pixel, Some(role)) if role != Role::Display => (size / 8.0).round().max(1.0) * 8.0,
            _ => size,
        };

        Self {
            font,
            size,
            line_height: props.line_height.unwrap_or(line_height),
            align: props.align,
            color: props.color,
            strike: props.strike,
            role,
            max_lines,
            is_optional: false,
        }
    }

    fn line(&self) -> f32 {
        (self.size * self.line_height).round()
    }
}

/// The part of the screen that a plugin fills.
#[derive(Clone, Copy)]
struct Space {
    width: f32,
    height: f32,
}

impl Space {
    /// Whether it's about the size of a whole TRMNL OG screen, instead of a part of one.
    fn is_whole(self) -> bool {
        self.is_tall() && self.width >= 600.0
    }

    fn is_tall(self) -> bool {
        self.height >= 420.0
    }

    fn padding(self) -> f32 {
        if self.is_tall() { 28.0 } else { 20.0 }
    }

    fn gap(self) -> f32 {
        if self.is_tall() { 14.0 } else { 10.0 }
    }
}

/// What to draw in the space that layout gives a node.
enum Content {
    Box { background: Option<Color>, border: f32 },
    Text { words: String, style: TextStyle },
    Svg { attributes: String, children: String },
    Chart { values: Vec<f32> },
}

/// A list, and its items until there's space to put them in.
struct List {
    id: NodeId,
    items: Vec<NodeId>,
    /// Whether to say how many there wasn't room for.
    more: bool,
    /// Whether it's inside another list, which has the pages.
    is_nested: bool,
}

/// Where a frame says which page it's on.
struct Badge {
    heading: NodeId,
    id: NodeId,
    text: NodeId,
}

/// How to show the next items in a list.
struct Arrangement {
    /// How many there's room for.
    shown: usize,
    columns: usize,
    /// The most lines for each piece of body text.
    lines: usize,
}

/// Turn what a plugin returned into SVG elements that fill a width and height, with one page of its lists. It has at
/// least `pages` of them. With the elements comes how many there are, since the longest list can have more.
pub fn to_svg(nodes: &[Node], (width, height): (u32, u32), page: u32, pages: u32) -> Result<(String, u32), String> {
    match nodes {
        [] => Err("`render` returned nothing to draw".to_owned()),
        [node @ Node::Element { name, .. }] if is_component(name) => {
            let space = Space {
                width: width as f32,
                height: height as f32,
            };

            let size = Size {
                width: length(space.width),
                height: length(space.height),
            };
            let (elements, pages, _) = Layout::new(space, page, pages).draw(node, size)?;

            Ok((elements, pages))
        }
        nodes => Ok((nodes.iter().map(svg).collect::<Result<_, _>>()?, pages)),
    }
}

/// Turn what a widget returned into SVG elements that fill a height, in a row that's as wide as it needs. With the
/// elements comes that width.
pub fn widget_to_svg(nodes: Vec<Node>, (width, height): (u32, u32)) -> Result<(String, u32), String> {
    let row = Node::Element {
        name: "Row".to_owned(),
        props: Map::from_iter([("align".to_owned(), "center".into()), ("gap".to_owned(), 6.into())]),
        children: nodes,
    };
    let space = Space {
        width: width as f32,
        height: height as f32,
    };
    let size = Size {
        width: auto(),
        height: length(space.height),
    };
    let (elements, _, width) = Layout::new(space, 1, 1).draw(&row, size)?;

    Ok((elements, width.ceil() as u32))
}

fn is_component(name: &str) -> bool {
    matches!(name, "Row" | "Column" | "Text" | "Frame" | "List" | "Chart")
}

/// Whether something in here takes whatever space is left, so that what holds it should too.
fn fills(node: &Node) -> bool {
    match node {
        Node::Element { name, props, children } => match name.as_str() {
            "Frame" | "List" | "Chart" => true,
            "Text" => props.get("size").is_some_and(|size| size == "display"),
            "Row" | "Column" => children.iter().any(fills),
            _ => false,
        },
        Node::Text(_) => false,
    }
}

/// Whether text in here can be shortened to make room.
fn gives_way(node: &Node) -> bool {
    match node {
        Node::Element { name, props, children } => match name.as_str() {
            "Text" => !props.get("size").is_some_and(Value::is_number),
            "Row" | "Column" => children.iter().any(gives_way),
            _ => false,
        },
        Node::Text(_) => false,
    }
}

struct Layout {
    space: Space,
    /// Which page of its lists to draw, counting from 1.
    page: u32,
    /// How many there are.
    pages: u32,
    badge: Option<Badge>,
    tree: TaffyTree<Content>,
    text: TextMeasurer,
    /// Those on the outside come first.
    lists: Vec<List>,
}

impl Layout {
    fn new(space: Space, page: u32, pages: u32) -> Self {
        Self {
            space,
            page,
            pages,
            badge: None,
            tree: TaffyTree::new(),
            text: TextMeasurer::default(),
            lists: Vec::new(),
        }
    }

    /// Draw a component at some size. With the elements comes how many pages it has, and how wide it is.
    fn draw(mut self, node: &Node, size: Size<Dimension>) -> Result<(String, u32, f32), String> {
        let root = self.add(node)?;

        // The outermost component fills its part of the screen...
        let mut style = self.tree.style(root).map_err(|error| error.to_string())?.clone();
        style.size = size;
        self.tree.set_style(root, style).map_err(|error| error.to_string())?;

        if self.lists.is_empty() {
            self.number_page()?;
        }
        self.arrange(root, Size::MAX_CONTENT)?;

        // A list only knows what it has room for once everything around it has a place...
        for list in std::mem::take(&mut self.lists) {
            self.fill(list)?;
            self.arrange(root, Size::MAX_CONTENT)?;
        }
        self.number_page()?;
        self.arrange(root, Size::MAX_CONTENT)?;

        let mut output = String::new();
        self.paint(root, Point::ZERO, &mut output)?;
        let width = self.tree.layout(root).map_err(|error| error.to_string())?.size.width;

        Ok((output, self.pages, width))
    }

    fn arrange(&mut self, root: NodeId, available: Size<AvailableSpace>) -> Result<(), String> {
        let Self { tree, text, .. } = self;

        tree.compute_layout_with_measure(root, available, |inputs, _, content, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| match content {
                    Some(Content::Text { words, style }) => {
                        let limit = known.width.unwrap_or(match available.width {
                            AvailableSpace::Definite(width) => width,
                            AvailableSpace::MinContent => 0.0,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        });

                        text.measure(words, style, limit, known)
                    }
                    _ => known.unwrap_or(Size::ZERO),
                },
            )
        })
        .map_err(|error| error.to_string())
    }

    /// Write the page in its badge, or take that away when there's only one.
    fn number_page(&mut self) -> Result<(), String> {
        let Some(Badge { heading, id, text }) = self.badge.take() else {
            return Ok(());
        };

        if self.pages == 1 {
            self.tree.remove_child(heading, id).map_err(|error| error.to_string())?;
        } else if let Some(Content::Text { words, .. }) = self.tree.get_node_context_mut(text) {
            *words = format!("{}/{}", self.page.min(self.pages), self.pages);
            self.tree.mark_dirty(text).map_err(|error| error.to_string())?;
        }

        Ok(())
    }

    /// Put a page of whole items in a list.
    fn fill(&mut self, list: List) -> Result<(), String> {
        let List {
            id,
            items,
            more,
            is_nested,
        } = list;
        let size = self.tree.layout(id).map_err(|error| error.to_string())?.size;
        let gap = self.space.gap();
        let note = TextProps {
            size: Some(TextSize::Role(Role::Detail)),
            ..TextProps::default()
        };
        let note = TextStyle::new(&note, self.space);
        let note_height = if more { note.line() + gap } else { 0.0 };

        let mut pages = Vec::new();
        let mut next = 0;
        loop {
            let end = items.len().min(next + MOST_ITEMS);
            let arrangement = self.arrange_items(&items[next..end], size, note_height)?;
            let start = next;
            next += arrangement.shown;
            pages.push((start, arrangement));
            if is_nested || next >= items.len() {
                break;
            }
        }
        if !is_nested {
            self.pages = self.pages.max(pages.len() as u32);
        }
        let (start, arrangement) = pages.swap_remove(pages.len().min(self.page as usize) - 1);

        let Arrangement { shown, columns, lines } = arrangement;
        let hidden = items.len() - start - shown;
        let shown = &items[start..start + shown];
        for item in shown {
            self.limit_lines(*item, lines)?;
        }
        let heights = self.item_heights(shown, column_width(size.width, columns))?;
        let rows: Vec<f32> = heights
            .chunks(columns)
            .map(|row| row.iter().copied().fold(0.0, f32::max))
            .collect();
        let note_height = if hidden > 0 { note_height } else { 0.0 };
        let spare = size.height - note_height - rows.iter().sum::<f32>() - gap * (rows.len().saturating_sub(1)) as f32;
        let has_charts = shown.iter().any(|item| self.has_chart(*item));

        let mut children = Vec::new();
        for row in shown.chunks(columns) {
            let style = Style {
                gap: Size::length(COLUMN_GAP),
                flex_shrink: 0.0,
                // Charts can use more height, and text can't.
                flex_grow: if has_charts { 1.0 } else { 0.0 },
                ..Style::default()
            };
            children.push(
                self.tree
                    .new_with_children(style, row)
                    .map_err(|error| error.to_string())?,
            );
        }

        if more && hidden > 0 {
            let style = Style {
                flex_shrink: 0.0,
                ..Style::default()
            };
            let words = format!("{hidden} more");
            children.push(self.leaf(style, Content::Text { words, style: note })?);
        }

        let mut style = self.tree.style(id).map_err(|error| error.to_string())?.clone();
        // Spread rows out a little, without losing sight of which belong together...
        let extra = if has_charts || children.len() < 2 {
            0.0
        } else {
            (spare / (children.len() - 1) as f32).clamp(0.0, 24.0).floor()
        };
        style.gap = Size::length(gap + extra);
        self.tree.set_style(id, style).map_err(|error| error.to_string())?;
        self.tree.set_children(id, &children).map_err(|error| error.to_string())
    }

    /// Choose how to show as many whole items as there's room for, and at least one.
    fn arrange_items(
        &mut self,
        items: &[NodeId],
        Size { width, height }: Size<f32>,
        note_height: f32,
    ) -> Result<Arrangement, String> {
        let gap = self.space.gap();
        let mut best: Option<(usize, usize, usize)> = None;

        // Cut text short only when the whole list doesn't fit. Two lines are easier to follow, so only settle for one to
        // avoid a very short list...
        'found: for lines in [usize::MAX, 2, 1] {
            for item in items {
                self.limit_lines(*item, lines)?;
            }
            for columns in [1, 2] {
                if columns == 2 && width < WIDE_LIST {
                    continue;
                }
                let heights = self.item_heights(items, column_width(width, columns))?;
                let count = |room: f32| {
                    let mut used = -gap;
                    heights
                        .chunks(columns)
                        .take_while(|row| {
                            used += gap + row.iter().copied().fold(0.0, f32::max);
                            used <= room + 1.0
                        })
                        .map(<[f32]>::len)
                        .sum::<usize>()
                };
                let mut shown = count(height);
                if shown < items.len() {
                    shown = count(height - note_height);
                }

                if lines == usize::MAX && shown < items.len() {
                    continue;
                }
                if best.is_none_or(|(most, ..)| shown > most) {
                    best = Some((shown, columns, lines));
                }
                if shown == items.len() {
                    break 'found;
                }
            }
            if best.is_some_and(|(shown, ..)| shown >= 3) {
                break;
            }
        }

        let (shown, columns, lines) = best.unwrap_or((0, 1, 1));

        Ok(Arrangement {
            shown: shown.max(1).min(items.len()),
            columns,
            lines,
        })
    }

    fn item_heights(&mut self, items: &[NodeId], width: f32) -> Result<Vec<f32>, String> {
        items
            .iter()
            .map(|item| {
                let mut style = self.tree.style(*item).map_err(|error| error.to_string())?.clone();
                style.size.width = length(width);
                style.flex_grow = 0.0;
                style.flex_shrink = 0.0;
                self.tree.set_style(*item, style).map_err(|error| error.to_string())?;
                self.arrange(*item, Size::MAX_CONTENT)?;

                Ok(self.tree.layout(*item).map_err(|error| error.to_string())?.size.height)
            })
            .collect()
    }

    fn limit_lines(&mut self, id: NodeId, lines: usize) -> Result<(), String> {
        if let Some(Content::Text { style, .. }) = self.tree.get_node_context_mut(id)
            && style.role == Some(Role::Body)
        {
            style.max_lines = lines;
            self.tree.mark_dirty(id).map_err(|error| error.to_string())?;
        }
        for child in self.tree.children(id).map_err(|error| error.to_string())? {
            self.limit_lines(child, lines)?;
        }

        Ok(())
    }

    fn has_chart(&self, id: NodeId) -> bool {
        matches!(self.tree.get_node_context(id), Some(Content::Chart { .. }))
            || self
                .tree
                .children(id)
                .is_ok_and(|children| children.into_iter().any(|child| self.has_chart(child)))
    }

    fn add(&mut self, node: &Node) -> Result<NodeId, String> {
        let Node::Element {
            name,
            props: given,
            children,
        } = node
        else {
            return Err("Put text inside <Text>".to_owned());
        };

        match name.as_str() {
            "Row" | "Column" => {
                let props: BoxProps = parse(name, given)?;
                let children = children
                    .iter()
                    .map(|child| self.add(child))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut style = box_style(&props, name == "Row");
                if fills(node) {
                    if props.grow.is_none() {
                        style.flex_grow = 1.0;
                    }
                    style.min_size.height = zero();
                } else if gives_way(node) {
                    style.min_size.height = zero();
                }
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
                let props: TextProps = parse(name, given)?;
                let words = children
                    .iter()
                    .map(|child| match child {
                        Node::Text(text) => Ok(text.as_str()),
                        Node::Element { name, .. } => Err(format!("<Text> can only hold text, not <{name}>")),
                    })
                    .collect::<Result<String, _>>()?;
                let text = TextStyle::new(&props, self.space);
                let mut style = Style {
                    size: Size {
                        width: dimension(props.width),
                        height: auto(),
                    },
                    ..grown(props.grow)
                };
                match text.role {
                    Some(Role::Display) => {
                        style.flex_grow = props.grow.unwrap_or(1.0);
                        style.flex_basis = length(0.0);
                        style.min_size = Size {
                            width: zero(),
                            height: length(SMALLEST_DISPLAY),
                        };
                    }
                    // Long text makes room for the rest, down to a line...
                    Some(_) => style.min_size.height = length(text.line()),
                    None => {}
                }

                self.leaf(style, Content::Text { words, style: text })
            }
            "Frame" => {
                let FrameProps { title, note } = parse(name, given)?;
                let (padding, gap) = (self.space.padding(), self.space.gap());
                let mut heading = vec![self.heading(title, Role::Title, false)?];
                if let Some(note) = note {
                    heading.push(self.heading(note, Role::Detail, true)?);
                }
                let badge = if self.badge.is_none() {
                    let (id, text) = self.badge()?;
                    heading.push(id);
                    Some((id, text))
                } else {
                    None
                };
                let heading = self.group(
                    Style {
                        align_items: AlignItems::CENTER,
                        gap: Size::length(12.0),
                        flex_shrink: 0.0,
                        ..Style::default()
                    },
                    &heading,
                )?;
                if let Some((id, text)) = badge {
                    self.badge = Some(Badge { heading, id, text });
                }
                let rule = self.leaf(
                    Style {
                        size: Size {
                            width: auto(),
                            height: length(2.0),
                        },
                        flex_shrink: 0.0,
                        ..Style::default()
                    },
                    Content::Box {
                        background: Some(Color::Black),
                        border: 0.0,
                    },
                )?;
                let children = children
                    .iter()
                    .map(|child| self.add(child))
                    .collect::<Result<Vec<_>, _>>()?;
                let body = self.group(filling(gap), &children)?;

                self.group(
                    Style {
                        padding: Rect::length(padding),
                        ..filling(gap)
                    },
                    &[heading, rule, body],
                )
            }
            "List" => {
                let ListProps { more } = parse(name, given)?;
                let id = self.group(filling(0.0), &[])?;
                let position = self.lists.len();
                let items = children
                    .iter()
                    .map(|child| self.add(child))
                    .collect::<Result<Vec<_>, _>>()?;
                for list in &mut self.lists[position..] {
                    list.is_nested = true;
                }
                let list = List {
                    id,
                    items,
                    more,
                    is_nested: false,
                };
                self.lists.insert(position, list);

                Ok(id)
            }
            "Chart" => {
                let ChartProps { values } = parse(name, given)?;
                let style = Style {
                    flex_grow: 1.0,
                    flex_basis: length(0.0),
                    min_size: Size {
                        width: length(48.0),
                        height: length(28.0),
                    },
                    ..Style::default()
                };

                self.leaf(style, Content::Chart { values })
            }
            "svg" => {
                let side = |side: &str| {
                    given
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
                    attributes: attributes(given)?,
                    children: children.iter().map(svg).collect::<Result<_, _>>()?,
                };

                self.leaf(style, content)
            }
            name => Err(format!("Put <{name}> inside <svg> to use it in a layout")),
        }
    }

    /// Part of a frame's heading.
    fn heading(&mut self, words: String, role: Role, is_optional: bool) -> Result<NodeId, String> {
        let props = TextProps {
            size: Some(TextSize::Role(role)),
            ..TextProps::default()
        };
        let text = TextStyle {
            is_optional,
            ..TextStyle::new(&props, self.space)
        };
        let style = Style {
            // The title takes what it needs before the note, and the space between them.
            flex_grow: if is_optional { 0.0 } else { 1.0 },
            flex_shrink: if is_optional { 1000.0 } else { 1.0 },
            min_size: Size {
                width: zero(),
                height: auto(),
            },
            max_size: Size {
                width: percent(1.0),
                height: auto(),
            },
            ..Style::default()
        };

        self.leaf(style, Content::Text { words, style: text })
    }

    /// White on black, so that it stands out from the note, with its text.
    fn badge(&mut self) -> Result<(NodeId, NodeId), String> {
        let props = TextProps {
            size: Some(TextSize::Role(Role::Detail)),
            color: Color::White,
            ..TextProps::default()
        };
        // Lists are arranged before anyone knows how many pages there are, so keep enough room.
        let words = "00/00".to_owned();
        let style = TextStyle::new(&props, self.space);
        let text = self.leaf(Style::default(), Content::Text { words, style })?;
        let id = self.group(
            Style {
                display: Display::Flex,
                flex_shrink: 0.0,
                justify_content: JustifyContent::CENTER,
                // The same width for most pages, so that turning one moves nothing else in the heading...
                min_size: Size {
                    width: length(36.0),
                    height: auto(),
                },
                padding: Rect {
                    left: length(6.0),
                    right: length(6.0),
                    top: length(1.0),
                    bottom: length(1.0),
                },
                ..Style::default()
            },
            &[text],
        )?;
        let content = Content::Box {
            background: Some(Color::Black),
            border: 0.0,
        };
        self.tree
            .set_node_context(id, Some(content))
            .map_err(|error| error.to_string())?;

        Ok((id, text))
    }

    fn group(&mut self, style: Style, children: &[NodeId]) -> Result<NodeId, String> {
        self.tree
            .new_with_children(style, children)
            .map_err(|error| error.to_string())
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
            Some(Content::Text { words, style }) => {
                let (lines, style) = self.text.fit(words, style, width, Some(height));
                let line_height = style.line();
                let (ascent, descent) = screen::font_height(style.font.attributes(), style.size);
                let leading = (line_height - ascent - descent) / 2.0;
                // Text that was sized to fill a space sits in the middle of it...
                let top = if style.role == Some(Role::Display) {
                    y + ((height - lines.len() as f32 * line_height) / 2.0).max(0.0)
                } else {
                    y
                };

                for (index, (line, line_width)) in lines.iter().enumerate() {
                    let space = width - line_width;
                    let indent = match style.align {
                        Align::Start | Align::Stretch => 0.0,
                        Align::Center => space / 2.0,
                        Align::End => space,
                    };
                    let baseline = top + index as f32 * line_height + leading + ascent;

                    // Whole pixels keep every copy of a letter the same shape...
                    write!(
                        output,
                        r#"<text x="{}" y="{}" {} font-size="{}" fill="{}"{}>{}</text>"#,
                        (x + indent).round(),
                        baseline.round(),
                        style.font.attributes(),
                        style.size,
                        style.color.name(),
                        if style.strike {
                            r#" text-decoration="line-through""#
                        } else {
                            ""
                        },
                        escape(line),
                    )
                    .expect("writing to a string never fails");
                }
            }
            Some(Content::Chart { values }) => {
                *output += &line_chart(values, x, y, width, height);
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
    /// The space text takes up when it can't be wider than a limit.
    fn measure(&mut self, words: &str, style: &TextStyle, limit: f32, known: Size<Option<f32>>) -> Size<f32> {
        // It takes the space it's given, instead of asking for some.
        if style.role == Some(Role::Display) {
            return known.unwrap_or(Size::ZERO);
        }

        // Text on one line can be shortened, but only until it stops making sense...
        let shortest = if style.max_lines == 1 { 6.0 * style.size } else { 0.0 };
        let (lines, style) = self.fit(words, style, limit.max(shortest), None);
        let widest = lines.iter().map(|(_, width)| *width).fold(0.0, f32::max);

        Size {
            width: known.width.unwrap_or(widest.ceil()),
            height: known.height.unwrap_or(lines.len() as f32 * style.line()),
        }
    }

    /// Choose a size, break text into lines and shorten it, to fit a width and maybe a height. With the lines come their
    /// widths. Text that a plugin chose the size of is only broken into lines.
    fn fit(
        &mut self,
        words: &str,
        style: &TextStyle,
        width: f32,
        height: Option<f32>,
    ) -> (Vec<(String, f32)>, TextStyle) {
        let Some(role) = style.role else {
            return (self.wrap(words, style, width), style.clone());
        };
        let mut style = style.clone();

        match role {
            Role::Display => style.size = self.largest(words, &style, width, height.unwrap_or(f32::INFINITY)),
            // A long title gets smaller before it needs another line...
            Role::Title => {
                let largest = style.size;
                'found: for count in 1..=style.max_lines {
                    for share in [1.0, 0.85, 0.7] {
                        style.size = (largest * share).round();
                        let lines = self.wrap(words, &style, width);
                        if lines.len() <= count && lines.iter().all(|(_, line_width)| *line_width <= width + 1.0) {
                            break 'found;
                        }
                    }
                }
            }
            _ => {}
        }

        let lines = self.wrap(words, &style, width);
        let room = height.map_or(usize::MAX, |height| {
            ((height + 1.0) / style.line()).floor().max(1.0) as usize
        });
        let lines = self.shorten(lines, &style, width, style.max_lines.min(room));
        if style.is_optional && lines.first().is_none_or(|(line, _)| line != words.trim()) {
            return (Vec::new(), style);
        }

        (lines, style)
    }

    /// The largest size, in pixels, at which all of the text fits.
    fn largest(&mut self, words: &str, style: &TextStyle, width: f32, height: f32) -> f32 {
        // The pixel font is only sharp at multiples of 8.
        let step = if style.font == Font::Pixel { 8.0 } else { 1.0 };
        let (mut low, mut high) = (SMALLEST_DISPLAY / step, (LARGEST_DISPLAY / step).floor());

        while low < high {
            let middle = ((low + high) / 2.0).ceil();
            let style = TextStyle {
                size: middle * step,
                ..style.clone()
            };
            let lines = self.wrap(words, &style, width);
            let is_small = lines.len() as f32 * style.line() <= height + 1.0
                && lines.iter().all(|(_, line_width)| *line_width <= width + 1.0);

            if is_small {
                low = middle;
            } else {
                high = middle - 1.0;
            }
        }

        low * step
    }

    /// Keep only so many lines, no wider than a limit, and end with an ellipsis where something is missing.
    fn shorten(
        &mut self,
        mut lines: Vec<(String, f32)>,
        style: &TextStyle,
        limit: f32,
        max_lines: usize,
    ) -> Vec<(String, f32)> {
        let is_cut = lines.len() > max_lines;
        lines.truncate(max_lines);
        let last = lines.len().saturating_sub(1);

        for (index, (line, width)) in lines.iter_mut().enumerate() {
            if *width <= limit + 1.0 && !(is_cut && index == last) {
                continue;
            }

            let mut kept = line.as_str();
            loop {
                let candidate = format!("{}…", kept.trim_end_matches([' ', ',', ':', ';', '.']));
                let candidate_width = self.width(&candidate, style);
                if candidate_width <= limit + 1.0 || kept.is_empty() {
                    (*line, *width) = (candidate, candidate_width);
                    break;
                }
                // Drop whole words, then letters from the last that's left.
                kept = match kept.rfind(' ') {
                    Some(end) => &kept[..end],
                    None => kept.char_indices().next_back().map_or("", |(end, _)| &kept[..end]),
                };
            }
        }

        lines
    }

    /// Break text into lines no wider than a limit, with the width of each. A long word gets a line to itself.
    fn wrap(&mut self, text: &str, style: &TextStyle, limit: f32) -> Vec<(String, f32)> {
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
                let longer_width = self.width(&longer, style);

                // Layout rounds widths to whole pixels, so allow for that...
                if !line.is_empty() && longer_width > limit + 1.0 {
                    lines.push((line, width));
                    line = word.to_owned();
                    width = self.width(word, style);
                } else {
                    line = longer;
                    width = longer_width;
                }
            }

            lines.push((line, width));
        }

        lines
    }

    fn width(&mut self, text: &str, style: &TextStyle) -> f32 {
        let font = style.font.attributes();

        *self
            .widths
            .entry(format!("{font} {} {text}", style.size))
            .or_insert_with(|| screen::text_width(font, style.size, &escape(text)))
    }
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

/// A column that takes whatever space is left.
fn filling(gap: f32) -> Style {
    Style {
        flex_direction: FlexDirection::Column,
        gap: Size::length(gap),
        min_size: Size::zero(),
        ..grown(Some(1.0))
    }
}

/// How wide a list has to be for two columns.
const WIDE_LIST: f32 = 560.0;
const COLUMN_GAP: f32 = 40.0;
/// More than any page has room for, so that a very long list doesn't measure the rest each time.
const MOST_ITEMS: usize = 100;

fn column_width(width: f32, columns: usize) -> f32 {
    ((width - (columns - 1) as f32 * COLUMN_GAP) / columns as f32).floor()
}

/// A line from the first value to the last, as tall as its space.
fn line_chart(values: &[f32], x: f32, y: f32, width: f32, height: f32) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let low = values.iter().copied().fold(f32::INFINITY, f32::min);
    let range = values.iter().copied().fold(f32::NEG_INFINITY, f32::max) - low;
    let mut points = String::new();

    for (index, value) in values.iter().enumerate() {
        let across = index as f32 / (values.len() - 1) as f32;
        let up = if range > 0.0 { (value - low) / range } else { 0.5 };
        write!(
            points,
            "{:.1},{:.1} ",
            x + 1.0 + across * (width - 2.0),
            y + height - 2.0 - up * (height - 4.0),
        )
        .expect("writing to a string never fails");
    }

    format!(r#"<polyline points="{points}" fill="none" stroke="black" stroke-width="2" stroke-linejoin="round"/>"#)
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

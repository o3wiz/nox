//! VS Code–inspired snippet parsing and live multi-tabstop editing state.
//!
//! Supported syntax:
//! - Tabstops: `$1`, `${1}`, `$2`, ..., and final cursor position `$0` / `${0}` (no placeholder).
//! - Placeholders: `${1:default}` with arbitrary nesting (`${1:another ${2:placeholder}}`).
//! - Linked mirrors: multiple occurrences of the same tabstop index stay synchronized while typing.
//! - Escaping: `\$`, `\\`, and `\}` (inside placeholders). Regex escapes such as `\d`, `\s`, `\b`,
//!   bare `$` not followed by a digit or `{` (e.g. end-of-line regex anchors), and balanced `{...}`
//!   inside placeholders (e.g. `${1:\d{3}}`) pass through verbatim.

use anyhow::{Result, bail};
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum SnippetNode {
    Text(String),
    Tabstop {
        index: usize,
        placeholder: Option<Vec<SnippetNode>>,
    },
}

/// Parsed snippet template validated for well-formed placeholders and acyclic nesting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedSnippet {
    nodes: Vec<SnippetNode>,
}

/// Human-readable preview of a snippet preset for the presets dropdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetPreview {
    /// Expanded display text (empty tabstops render as `$N` so they remain visible).
    pub text: String,
    /// Sorted, non-overlapping UTF-8 byte ranges in `text` representing placeholders/tabstops.
    pub highlight_ranges: Vec<Range<usize>>,
}

/// Visual role of a tracked snippet span for inline search-bar highlighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnippetVisualKind {
    /// Primary editable occurrence of the currently active tabstop.
    ActivePrimary,
    /// Linked mirror occurrence of the currently active tabstop.
    ActiveMirror,
    /// Non-active positive tabstop (`$2`, `$3`, …).
    InactiveTabstop,
    /// Explicit `$0` final cursor marker.
    FinalStop,
}

/// Visual span in UTF-8 byte coordinates for rendering inline tabstop highlights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetVisualSpan {
    pub range: Range<usize>,
    pub kind: SnippetVisualKind,
}

/// Result of instantiating a [`ParsedSnippet`] into a search input buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnippetInstantiation {
    /// Interactive snippet with one or more positive tabstops (`$1`, `$2`, …).
    Interactive(SnippetSession),
    /// Snippet containing only `$0` (no positive tabstops): place caret at `final_offset` without
    /// entering snippet mode.
    FinalCursorOnly { text: String, final_offset: usize },
    /// Plain snippet with no tabstops at all.
    Plain { text: String },
}

impl SnippetInstantiation {
    /// Returns the expanded initial search text for this instantiation.
    pub fn text(&self) -> &str {
        match self {
            Self::Interactive(session) => session.text(),
            Self::FinalCursorOnly { text, .. } | Self::Plain { text } => text,
        }
    }
}

/// Result of applying a user text edit to an active [`SnippetSession`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnippetEditOutcome {
    /// Edit stayed inside the active tabstop.
    /// When `synced_text` is `Some`, mirror occurrences were updated and the input buffer must be
    /// replaced with `synced_text` and selection restored to `selection`.
    Updated {
        synced_text: Option<String>,
        selection: Range<usize>,
    },
    /// Edit touched text outside the active tabstop; snippet mode should exit and keep the user's
    /// edited text as-is.
    Exit,
}

/// Result of advancing to the next placeholder (`Tab`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnippetNavOutcome {
    /// Moved to another positive tabstop; select `range`.
    Jump(Range<usize>),
    /// Reached `$0` (explicit or end-of-snippet); move caret to `final_offset` and exit snippet mode.
    Finish(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrackedSpan {
    id: usize,
    tabstop: usize,
    range: Range<usize>,
    is_primary: bool,
    parent: Option<usize>,
}

/// Live snippet editing session tracking the current search input buffer, linked tabstop spans,
/// nested placeholders, and final `$0` position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetSession {
    text: String,
    spans: Vec<TrackedSpan>,
    final_offset: usize,
    has_explicit_final: bool,
    active_tabstop: usize,
}

impl ParsedSnippet {
    /// Parses and validates a VS Code–inspired snippet string.
    pub fn parse(input: &str) -> Result<Self> {
        let mut parser = Parser::new(input);
        let nodes = parser.parse_nodes(false)?;
        let parsed = Self { nodes };
        parsed.validate_no_cycles()?;
        Ok(parsed)
    }

    /// Returns whether this snippet defines any tabstops (including `$0`).
    pub fn has_tabstops(&self) -> bool {
        fn contains_tabstop(nodes: &[SnippetNode]) -> bool {
            nodes.iter().any(|node| match node {
                SnippetNode::Text(_) => false,
                SnippetNode::Tabstop { .. } => true,
            })
        }
        contains_tabstop(&self.nodes)
    }

    /// Returns whether this snippet defines any interactive positive tabstops (`$1`, `$2`, …).
    pub fn has_interactive_tabstops(&self) -> bool {
        fn contains_positive(nodes: &[SnippetNode]) -> bool {
            nodes.iter().any(|node| match node {
                SnippetNode::Text(_) => false,
                SnippetNode::Tabstop { index, placeholder } => {
                    *index > 0 || placeholder.as_deref().is_some_and(contains_positive)
                }
            })
        }
        contains_positive(&self.nodes)
    }

    /// Returns the default expanded text (placeholders replaced with default values, empty tabstops
    /// expanded to empty string, `$0` omitted).
    pub fn default_text(&self) -> String {
        let defaults = self.collect_defaults();
        let mut out = String::new();
        let mut active_indices = HashSet::new();
        expand_nodes_text(
            &self.nodes,
            &defaults,
            false,
            false,
            &mut active_indices,
            &mut out,
        );
        out
    }

    /// Returns expanded text suitable for compile-time regex validation: default placeholder values
    /// are used when non-empty, and empty positive tabstops receive a safe placeholder token (`x`)
    /// so regex templates such as `[${1}]+` validate cleanly while genuine syntax errors fail.
    pub fn validation_regex_text(&self) -> String {
        let defaults = self.collect_defaults();
        let mut out = String::new();
        let mut active_indices = HashSet::new();
        expand_nodes_text(
            &self.nodes,
            &defaults,
            true,
            false,
            &mut active_indices,
            &mut out,
        );
        out
    }

    /// Builds a dropdown preview string with highlighted UTF-8 byte ranges for placeholders and
    /// tabstops. Empty positive tabstops display as `$N` so they remain visible in the menu.
    pub fn preview(&self) -> SnippetPreview {
        let defaults = self.collect_defaults();
        let mut text = String::new();
        let mut raw_ranges = Vec::new();
        let mut active_indices = HashSet::new();
        build_preview_nodes(
            &self.nodes,
            &defaults,
            0,
            &mut active_indices,
            &mut text,
            &mut raw_ranges,
        );
        // Merge overlapping/nested ranges so `StyledText::with_highlights` gets strictly
        // sorted, non-overlapping ranges.
        raw_ranges.sort_by_key(|r| (r.start, r.end));
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(raw_ranges.len());
        for range in raw_ranges {
            if range.is_empty() {
                continue;
            }
            if let Some(last) = merged.last_mut()
                && range.start <= last.end
            {
                last.end = last.end.max(range.end);
            } else {
                merged.push(range);
            }
        }
        SnippetPreview {
            text,
            highlight_ranges: merged,
        }
    }

    /// Instantiates this snippet as a standalone search input (optionally regex-escaping literal
    /// content when embedding a literal preset inside a regex search).
    pub fn instantiate(&self, escape_literal_for_regex: bool) -> SnippetInstantiation {
        self.instantiate_with_wrapper("", "", escape_literal_for_regex)
    }

    /// Instantiates this snippet surrounded by `prefix` and `suffix` (used when appending a preset
    /// onto an existing regex query with `|` and optional inline `(?-i:...)` / `\b(?:...)\b`
    /// wrappers).
    pub fn instantiate_with_wrapper(
        &self,
        prefix: &str,
        suffix: &str,
        escape_literal_for_regex: bool,
    ) -> SnippetInstantiation {
        let defaults = self.collect_defaults();
        let primary_occurrences = self.choose_primary_occurrences();

        let mut builder = InstantiationBuilder {
            text: String::from(prefix),
            spans: Vec::new(),
            next_span_id: 0,
            explicit_final: None,
            occurrence_counts: BTreeMap::new(),
            primary_occurrences,
            defaults: &defaults,
            escape_literal_for_regex,
        };
        builder.emit_nodes(&self.nodes, None, false);
        let snippet_end = builder.text.len();
        builder.text.push_str(suffix);

        let positive_indices: Vec<usize> = {
            let mut set: Vec<usize> = builder
                .spans
                .iter()
                .filter(|s| s.is_primary)
                .map(|s| s.tabstop)
                .collect();
            set.sort_unstable();
            set.dedup();
            set
        };

        if let Some(&first_tabstop) = positive_indices.first() {
            let (final_offset, has_explicit_final) = match builder.explicit_final {
                Some(offset) => (offset, true),
                None => (snippet_end, false),
            };
            SnippetInstantiation::Interactive(SnippetSession {
                text: builder.text,
                spans: builder.spans,
                final_offset,
                has_explicit_final,
                active_tabstop: first_tabstop,
            })
        } else if let Some(final_offset) = builder.explicit_final {
            SnippetInstantiation::FinalCursorOnly {
                text: builder.text,
                final_offset,
            }
        } else {
            SnippetInstantiation::Plain { text: builder.text }
        }
    }

    fn validate_no_cycles(&self) -> Result<()> {
        let defaults = self.collect_defaults();

        // Check direct nesting inside AST placeholders (e.g. `${1:foo $1}`).
        fn check_ast_nesting(nodes: &[SnippetNode], ancestors: &mut Vec<usize>) -> Result<()> {
            for node in nodes {
                if let SnippetNode::Tabstop { index, placeholder } = node {
                    if *index > 0 && ancestors.contains(index) {
                        bail!("Tabstop ${index} cannot be nested inside itself");
                    }
                    if let Some(children) = placeholder {
                        ancestors.push(*index);
                        check_ast_nesting(children, ancestors)?;
                        ancestors.pop();
                    }
                }
            }
            Ok(())
        }
        check_ast_nesting(&self.nodes, &mut Vec::new())?;

        // Check indirect cycles through linked placeholder defaults (e.g. `${1:$2} ${2:$1}`).
        fn collect_deps(nodes: &[SnippetNode], out: &mut HashSet<usize>) {
            for node in nodes {
                if let SnippetNode::Tabstop { index, placeholder } = node {
                    if *index > 0 {
                        out.insert(*index);
                    }
                    if let Some(children) = placeholder {
                        collect_deps(children, out);
                    }
                }
            }
        }

        let mut graph: BTreeMap<usize, HashSet<usize>> = BTreeMap::new();
        for (&idx, nodes) in &defaults {
            let mut deps = HashSet::new();
            collect_deps(nodes, &mut deps);
            graph.insert(idx, deps);
        }

        fn dfs(
            node: usize,
            graph: &BTreeMap<usize, HashSet<usize>>,
            visiting: &mut HashSet<usize>,
            visited: &mut HashSet<usize>,
        ) -> Result<()> {
            if visited.contains(&node) {
                return Ok(());
            }
            if !visiting.insert(node) {
                bail!("Cyclic tabstop reference involving ${node}");
            }
            if let Some(deps) = graph.get(&node) {
                for &dep in deps {
                    dfs(dep, graph, visiting, visited)?;
                }
            }
            visiting.remove(&node);
            visited.insert(node);
            Ok(())
        }

        let mut visited = HashSet::new();
        for &idx in graph.keys() {
            dfs(idx, &graph, &mut HashSet::new(), &mut visited)?;
        }
        Ok(())
    }

    /// Collects the first non-empty placeholder body for each positive tabstop index.
    fn collect_defaults(&self) -> BTreeMap<usize, Vec<SnippetNode>> {
        fn walk(nodes: &[SnippetNode], out: &mut BTreeMap<usize, Vec<SnippetNode>>) {
            for node in nodes {
                if let SnippetNode::Tabstop { index, placeholder } = node
                    && *index > 0
                    && let Some(children) = placeholder
                {
                    if !children.is_empty() {
                        out.entry(*index).or_insert_with(|| children.clone());
                    }
                    walk(children, out);
                }
            }
        }
        let mut defaults = BTreeMap::new();
        walk(&self.nodes, &mut defaults);
        defaults
    }

    /// Chooses which occurrence ordinal (0-based per tabstop index) becomes the primary editable
    /// span: prefers the first occurrence carrying a placeholder body (so nested placeholders live
    /// inside the primary span), falling back to occurrence `0`.
    fn choose_primary_occurrences(&self) -> BTreeMap<usize, usize> {
        fn walk(
            nodes: &[SnippetNode],
            counts: &mut BTreeMap<usize, usize>,
            chosen: &mut BTreeMap<usize, usize>,
        ) {
            for node in nodes {
                if let SnippetNode::Tabstop { index, placeholder } = node {
                    if *index > 0 {
                        let ordinal = *counts.entry(*index).or_insert(0);
                        *counts.get_mut(index).unwrap() += 1;
                        if placeholder.is_some() {
                            chosen.entry(*index).or_insert(ordinal);
                        }
                    }
                    if let Some(children) = placeholder {
                        walk(children, counts, chosen);
                    }
                }
            }
        }
        let mut counts = BTreeMap::new();
        let mut chosen = BTreeMap::new();
        walk(&self.nodes, &mut counts, &mut chosen);
        for &index in counts.keys() {
            chosen.entry(index).or_insert(0);
        }
        chosen
    }
}

struct InstantiationBuilder<'a> {
    text: String,
    spans: Vec<TrackedSpan>,
    next_span_id: usize,
    explicit_final: Option<usize>,
    occurrence_counts: BTreeMap<usize, usize>,
    primary_occurrences: BTreeMap<usize, usize>,
    defaults: &'a BTreeMap<usize, Vec<SnippetNode>>,
    escape_literal_for_regex: bool,
}

impl InstantiationBuilder<'_> {
    fn emit_nodes(&mut self, nodes: &[SnippetNode], parent: Option<usize>, mirror_only: bool) {
        for node in nodes {
            match node {
                SnippetNode::Text(chunk) => {
                    if self.escape_literal_for_regex {
                        self.text.push_str(&regex::escape(chunk));
                    } else {
                        self.text.push_str(chunk);
                    }
                }
                SnippetNode::Tabstop { index, placeholder } => {
                    if *index == 0 {
                        if !mirror_only && self.explicit_final.is_none() {
                            self.explicit_final = Some(self.text.len());
                        }
                        continue;
                    }

                    if mirror_only {
                        // Inside a mirror expansion, expand defaults flat without creating extra
                        // primary/nested tabstops.
                        if let Some(children) = placeholder {
                            self.emit_nodes(children, parent, true);
                        } else if let Some(default_children) = self.defaults.get(index) {
                            self.emit_nodes(default_children, parent, true);
                        }
                        continue;
                    }

                    let ordinal = *self.occurrence_counts.entry(*index).or_insert(0);
                    *self.occurrence_counts.get_mut(index).unwrap() += 1;
                    let is_primary = self.primary_occurrences.get(index) == Some(&ordinal);

                    let span_id = self.next_span_id;
                    self.next_span_id += 1;
                    let start = self.text.len();
                    let span_pos = self.spans.len();
                    self.spans.push(TrackedSpan {
                        id: span_id,
                        tabstop: *index,
                        range: start..start,
                        is_primary,
                        parent,
                    });

                    if is_primary {
                        if let Some(children) = placeholder {
                            if !children.is_empty() {
                                self.emit_nodes(children, Some(span_id), false);
                            } else if let Some(default_children) = self.defaults.get(index) {
                                self.emit_nodes(default_children, Some(span_id), true);
                            }
                        } else if let Some(default_children) = self.defaults.get(index) {
                            self.emit_nodes(default_children, Some(span_id), true);
                        }
                    } else if let Some(default_children) = self.defaults.get(index) {
                        self.emit_nodes(default_children, None, true);
                    } else if let Some(children) = placeholder {
                        self.emit_nodes(children, None, true);
                    }

                    let end = self.text.len();
                    self.spans[span_pos].range = start..end;
                }
            }
        }
    }
}

fn expand_nodes_text(
    nodes: &[SnippetNode],
    defaults: &BTreeMap<usize, Vec<SnippetNode>>,
    fill_empty_for_regex_validation: bool,
    escape_literal_for_regex: bool,
    active_indices: &mut HashSet<usize>,
    out: &mut String,
) {
    for node in nodes {
        match node {
            SnippetNode::Text(chunk) => {
                if escape_literal_for_regex {
                    out.push_str(&regex::escape(chunk));
                } else {
                    out.push_str(chunk);
                }
            }
            SnippetNode::Tabstop { index, placeholder } => {
                if *index == 0 {
                    continue;
                }
                if !active_indices.insert(*index) {
                    continue;
                }
                let before = out.len();
                if let Some(children) = placeholder.as_deref().filter(|c| !c.is_empty()) {
                    expand_nodes_text(
                        children,
                        defaults,
                        fill_empty_for_regex_validation,
                        escape_literal_for_regex,
                        active_indices,
                        out,
                    );
                } else if let Some(default_children) = defaults.get(index) {
                    expand_nodes_text(
                        default_children,
                        defaults,
                        fill_empty_for_regex_validation,
                        escape_literal_for_regex,
                        active_indices,
                        out,
                    );
                }
                if fill_empty_for_regex_validation && out.len() == before {
                    out.push('x');
                }
                active_indices.remove(index);
            }
        }
    }
}

fn build_preview_nodes(
    nodes: &[SnippetNode],
    defaults: &BTreeMap<usize, Vec<SnippetNode>>,
    depth: usize,
    active_indices: &mut HashSet<usize>,
    out: &mut String,
    ranges: &mut Vec<Range<usize>>,
) {
    for node in nodes {
        match node {
            SnippetNode::Text(chunk) => out.push_str(chunk),
            SnippetNode::Tabstop { index, placeholder } => {
                if *index == 0 {
                    continue;
                }
                if !active_indices.insert(*index) {
                    continue;
                }
                let start = out.len();
                if let Some(children) = placeholder.as_deref().filter(|c| !c.is_empty()) {
                    build_preview_nodes(children, defaults, depth + 1, active_indices, out, ranges);
                } else if let Some(default_children) = defaults.get(index) {
                    build_preview_nodes(
                        default_children,
                        defaults,
                        depth + 1,
                        active_indices,
                        out,
                        ranges,
                    );
                } else {
                    out.push('$');
                    out.push_str(&index.to_string());
                }
                let end = out.len();
                if depth == 0 && start < end {
                    ranges.push(start..end);
                }
                active_indices.remove(index);
            }
        }
    }
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse_nodes(&mut self, in_placeholder: bool) -> Result<Vec<SnippetNode>> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        let mut brace_depth = 0usize;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'\\' => {
                    if self.pos + 1 < self.bytes.len() {
                        let next = self.bytes[self.pos + 1];
                        let is_escaped =
                            next == b'$' || next == b'\\' || (in_placeholder && next == b'}');
                        if is_escaped {
                            text.push(next as char);
                            self.pos += 2;
                            continue;
                        }
                    }
                    text.push('\\');
                    self.pos += 1;
                }
                b'{' if in_placeholder => {
                    brace_depth += 1;
                    text.push('{');
                    self.pos += 1;
                }
                b'}' if in_placeholder => {
                    if brace_depth > 0 {
                        brace_depth -= 1;
                        text.push('}');
                        self.pos += 1;
                    } else {
                        self.pos += 1;
                        if !text.is_empty() {
                            nodes.push(SnippetNode::Text(text));
                        }
                        return Ok(nodes);
                    }
                }
                b'$' => {
                    if self.pos + 1 < self.bytes.len() {
                        let next = self.bytes[self.pos + 1];
                        if next.is_ascii_digit() {
                            if !text.is_empty() {
                                nodes.push(SnippetNode::Text(std::mem::take(&mut text)));
                            }
                            self.pos += 1;
                            let index = self.parse_index()?;
                            nodes.push(SnippetNode::Tabstop {
                                index,
                                placeholder: None,
                            });
                            continue;
                        } else if next == b'{' {
                            if !text.is_empty() {
                                nodes.push(SnippetNode::Text(std::mem::take(&mut text)));
                            }
                            self.pos += 2; // consume `${`
                            let node = self.parse_braced_tabstop()?;
                            nodes.push(node);
                            continue;
                        }
                    }
                    // Bare `$` not followed by digit or `{` (e.g. regex end-of-line anchor).
                    text.push('$');
                    self.pos += 1;
                }
                _ => {
                    let ch = self.input[self.pos..].chars().next().unwrap();
                    text.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }

        if in_placeholder {
            bail!("Unclosed snippet placeholder (missing '}}')");
        }
        if !text.is_empty() {
            nodes.push(SnippetNode::Text(text));
        }
        Ok(nodes)
    }

    fn parse_index(&mut self) -> Result<usize> {
        let start = self.pos;
        let mut value = 0usize;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            let digit = usize::from(self.bytes[self.pos] - b'0');
            value = value
                .checked_mul(10)
                .and_then(|v| v.checked_add(digit))
                .ok_or_else(|| anyhow::anyhow!("Snippet tabstop index overflow"))?;
            self.pos += 1;
        }
        if self.pos == start {
            bail!("Expected tabstop index in snippet placeholder");
        }
        Ok(value)
    }

    fn parse_braced_tabstop(&mut self) -> Result<SnippetNode> {
        if self.pos >= self.bytes.len() || !self.bytes[self.pos].is_ascii_digit() {
            bail!("Invalid snippet placeholder: expected numeric tabstop index after '${{'");
        }
        let index = self.parse_index()?;
        if self.pos >= self.bytes.len() {
            bail!("Unclosed snippet tabstop '${{{index}' (missing '}}')");
        }
        match self.bytes[self.pos] {
            b'}' => {
                self.pos += 1;
                Ok(SnippetNode::Tabstop {
                    index,
                    placeholder: None,
                })
            }
            b':' => {
                if index == 0 {
                    bail!("Tabstop $0 cannot have a placeholder value");
                }
                self.pos += 1; // consume ':'
                let children = self.parse_nodes(true)?;
                Ok(SnippetNode::Tabstop {
                    index,
                    placeholder: Some(children),
                })
            }
            other => {
                bail!(
                    "Invalid snippet placeholder '${{{index}{}': expected ':' or '}}'",
                    other as char
                );
            }
        }
    }
}

impl SnippetSession {
    /// Returns the current expanded search text tracked by this session.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the currently active positive tabstop index (e.g. `1`, `2`, …).
    pub fn active_tabstop(&self) -> usize {
        self.active_tabstop
    }

    /// Returns the UTF-8 byte range of the active tabstop's primary editable occurrence.
    pub fn current_selection(&self) -> Range<usize> {
        self.active_primary_span()
            .map(|span| span.range.clone())
            .unwrap_or(self.final_offset..self.final_offset)
    }

    /// Returns `(current_step_1_based, total_surviving_positive_tabstops)` for UI display.
    pub fn active_step(&self) -> (usize, usize) {
        let stops = self.surviving_tabstops();
        let pos = stops
            .iter()
            .position(|&idx| idx == self.active_tabstop)
            .map_or(1, |idx| idx + 1);
        (pos, stops.len().max(1))
    }

    /// Returns the current UTF-8 byte offset of an explicit `$0` stop, or `None` if `$0` was not
    /// explicitly written in the snippet. Used by `Escape` (`ExitSnippet`).
    pub fn explicit_final_offset(&self) -> Option<usize> {
        self.has_explicit_final.then_some(self.final_offset)
    }

    /// Returns the final `$0` byte offset (explicit `$0` if specified, otherwise end of inserted
    /// snippet).
    pub fn final_offset(&self) -> usize {
        self.final_offset
    }

    /// Returns `true` when `selection` stays inside the active primary tabstop span.
    pub fn contains_selection(&self, selection: Range<usize>) -> bool {
        let Some(active) = self.active_primary_span() else {
            return false;
        };
        selection.start >= active.range.start && selection.end <= active.range.end
    }

    /// Returns visual spans for painting inline tabstop highlights in the search input.
    pub fn visual_spans(&self) -> Vec<SnippetVisualSpan> {
        let mut out = Vec::with_capacity(self.spans.len() + usize::from(self.has_explicit_final));
        for span in &self.spans {
            let kind = if span.tabstop == self.active_tabstop {
                if span.is_primary {
                    SnippetVisualKind::ActivePrimary
                } else {
                    SnippetVisualKind::ActiveMirror
                }
            } else {
                SnippetVisualKind::InactiveTabstop
            };
            out.push(SnippetVisualSpan {
                range: span.range.clone(),
                kind,
            });
        }
        if self.has_explicit_final {
            out.push(SnippetVisualSpan {
                range: self.final_offset..self.final_offset,
                kind: SnippetVisualKind::FinalStop,
            });
        }
        out
    }

    /// Advances to the next surviving positive tabstop, or finishes at `$0` when past the last one.
    pub fn next_placeholder(&mut self) -> SnippetNavOutcome {
        let stops = self.surviving_tabstops();
        if let Some(&next) = stops.iter().find(|&&idx| idx > self.active_tabstop) {
            self.active_tabstop = next;
            SnippetNavOutcome::Jump(self.current_selection())
        } else {
            SnippetNavOutcome::Finish(self.final_offset)
        }
    }

    /// Moves to the previous surviving positive tabstop, wrapping around from the first (`$1`) to
    /// the last (`$n`).
    pub fn previous_placeholder(&mut self) -> Range<usize> {
        let stops = self.surviving_tabstops();
        if let Some(&prev) = stops.iter().rev().find(|&&idx| idx < self.active_tabstop) {
            self.active_tabstop = prev;
        } else if let Some(&last) = stops.last() {
            self.active_tabstop = last;
        }
        self.current_selection()
    }

    /// Processes a user text edit against the active tabstop, updating nested child spans and
    /// synchronizing all linked mirror occurrences (including mirrors of enclosing ancestor
    /// tabstops).
    pub fn apply_text_change(
        &mut self,
        new_text: &str,
        new_selection: Range<usize>,
    ) -> SnippetEditOutcome {
        let Some(active_id) = self.active_primary_span().map(|s| s.id) else {
            return SnippetEditOutcome::Exit;
        };
        let old_range = self.span_by_id(active_id).unwrap().range.clone();
        let prefix_len = old_range.start;
        let suffix_len = self.text.len() - old_range.end;

        if new_text.len() < prefix_len + suffix_len
            || new_text.as_bytes()[..prefix_len] != self.text.as_bytes()[..prefix_len]
            || new_text.as_bytes()[new_text.len() - suffix_len..]
                != self.text.as_bytes()[old_range.end..]
        {
            return SnippetEditOutcome::Exit;
        }

        let new_active_end = new_text.len() - suffix_len;
        let new_active_range = prefix_len..new_active_end;
        let delta = new_active_end as isize - old_range.end as isize;

        // Determine exact inner edit range within `old_range` to adjust/drop nested child spans.
        let old_inner = &self.text[old_range.clone()];
        let new_inner = &new_text[new_active_range.clone()];
        let caret_in_inner = new_selection
            .end
            .saturating_sub(prefix_len)
            .min(new_inner.len());
        let common_prefix = common_prefix_char_boundary(old_inner, new_inner, caret_in_inner);
        let common_suffix =
            common_suffix_char_boundary(&old_inner[common_prefix..], &new_inner[common_prefix..]);

        let edit_old = (prefix_len + common_prefix)..(old_range.end - common_suffix);
        let edit_new_len = new_inner.len() - common_prefix - common_suffix;
        let edit_delta = edit_new_len as isize - (edit_old.end - edit_old.start) as isize;

        let ancestors = self.ancestor_ids(active_id);
        let descendants = self.descendant_ids(active_id);

        // Identify nested descendants invalidated by the inner edit.
        let mut dropped = HashSet::new();
        for &desc_id in &descendants {
            let d_range = self.span_by_id(desc_id).unwrap().range.clone();
            if edit_old.end <= d_range.start || d_range.end <= edit_old.start {
                continue;
            }
            let edit_strictly_inside =
                d_range.start <= edit_old.start && edit_old.end <= d_range.end;
            let full_replacement = edit_old.start <= d_range.start
                && d_range.end <= edit_old.end
                && !edit_old.is_empty();
            if !edit_strictly_inside || full_replacement {
                dropped.insert(desc_id);
            }
        }
        // Any descendant of a dropped span is also dropped.
        if !dropped.is_empty() {
            let mut changed = true;
            while changed {
                changed = false;
                for span in &self.spans {
                    if !dropped.contains(&span.id)
                        && span.parent.is_some_and(|p| dropped.contains(&p))
                    {
                        dropped.insert(span.id);
                        changed = true;
                    }
                }
            }
        }

        // Apply primary edit range shifts to all surviving spans.
        self.spans.retain(|s| !dropped.contains(&s.id));
        for span in &mut self.spans {
            if span.id == active_id {
                span.range = new_active_range.clone();
            } else if ancestors.contains(&span.id) {
                span.range.end = shift_offset(span.range.end, delta);
            } else if descendants.contains(&span.id) {
                if span.range.start >= edit_old.end {
                    span.range.start = shift_offset(span.range.start, edit_delta);
                    span.range.end = shift_offset(span.range.end, edit_delta);
                } else if span.range.end > edit_old.start {
                    span.range.end = shift_offset(span.range.end, edit_delta);
                }
            } else if span.range.start >= old_range.end {
                span.range.start = shift_offset(span.range.start, delta);
                span.range.end = shift_offset(span.range.end, delta);
            }
        }
        if self.final_offset >= edit_old.end {
            self.final_offset = shift_offset(self.final_offset, edit_delta);
        } else if self.final_offset > edit_old.start {
            self.final_offset = edit_old.start + edit_new_len;
        }
        self.text = new_text.to_owned();

        // Synchronize all linked mirrors until fixed point (handles mirrors of active tabstop,
        // mirrors of enclosing ancestors, and mirrors nested inside other tabstops).
        let mut adjusted_selection = new_selection;
        let mut mirrors_changed = false;
        let max_passes = self.spans.len().max(1);
        for _ in 0..max_passes {
            let mut pass_changed = false;
            let primary_ids: Vec<(usize, usize)> = self
                .spans
                .iter()
                .filter(|s| s.is_primary)
                .map(|s| (s.id, s.tabstop))
                .collect();

            for (primary_id, tabstop) in primary_ids {
                let Some(primary_range) = self.span_by_id(primary_id).map(|s| s.range.clone())
                else {
                    continue;
                };
                let replacement = self.text[primary_range].to_owned();
                let mirror_ids: Vec<usize> = self
                    .spans
                    .iter()
                    .filter(|s| !s.is_primary && s.tabstop == tabstop)
                    .map(|s| s.id)
                    .collect();

                for mirror_id in mirror_ids {
                    let Some(m_range) = self.span_by_id(mirror_id).map(|s| s.range.clone()) else {
                        continue;
                    };
                    if self.text[m_range.clone()] == replacement {
                        continue;
                    }
                    let m_delta =
                        replacement.len() as isize - (m_range.end - m_range.start) as isize;
                    self.text.replace_range(m_range.clone(), &replacement);
                    let m_ancestors = self.ancestor_ids(mirror_id);

                    for span in &mut self.spans {
                        if span.id == mirror_id {
                            span.range = m_range.start..(m_range.start + replacement.len());
                        } else if m_ancestors.contains(&span.id) {
                            span.range.end = shift_offset(span.range.end, m_delta);
                        } else if span.range.start >= m_range.end {
                            span.range.start = shift_offset(span.range.start, m_delta);
                            span.range.end = shift_offset(span.range.end, m_delta);
                        }
                    }

                    if self.final_offset >= m_range.end {
                        self.final_offset = shift_offset(self.final_offset, m_delta);
                    } else if self.final_offset > m_range.start {
                        self.final_offset = m_range.start + replacement.len();
                    }

                    if m_range.end <= adjusted_selection.start {
                        adjusted_selection.start = shift_offset(adjusted_selection.start, m_delta);
                        adjusted_selection.end = shift_offset(adjusted_selection.end, m_delta);
                    }

                    mirrors_changed = true;
                    pass_changed = true;
                }
            }
            if !pass_changed {
                break;
            }
        }

        SnippetEditOutcome::Updated {
            synced_text: mirrors_changed.then(|| self.text.clone()),
            selection: adjusted_selection,
        }
    }

    fn surviving_tabstops(&self) -> Vec<usize> {
        let mut stops: Vec<usize> = self
            .spans
            .iter()
            .filter(|s| s.is_primary)
            .map(|s| s.tabstop)
            .collect();
        stops.sort_unstable();
        stops.dedup();
        stops
    }

    fn active_primary_span(&self) -> Option<&TrackedSpan> {
        self.spans
            .iter()
            .find(|s| s.is_primary && s.tabstop == self.active_tabstop)
    }

    fn span_by_id(&self, id: usize) -> Option<&TrackedSpan> {
        self.spans.iter().find(|s| s.id == id)
    }

    fn ancestor_ids(&self, id: usize) -> HashSet<usize> {
        let mut out = HashSet::new();
        let mut current = self.span_by_id(id).and_then(|s| s.parent);
        while let Some(parent_id) = current {
            if !out.insert(parent_id) {
                break;
            }
            current = self.span_by_id(parent_id).and_then(|s| s.parent);
        }
        out
    }

    fn descendant_ids(&self, root_id: usize) -> HashSet<usize> {
        let mut out = HashSet::new();
        for span in &self.spans {
            let mut cur = span.parent;
            while let Some(parent_id) = cur {
                if parent_id == root_id {
                    out.insert(span.id);
                    break;
                }
                cur = self.span_by_id(parent_id).and_then(|s| s.parent);
            }
        }
        out
    }
}

fn shift_offset(offset: usize, delta: isize) -> usize {
    (offset as isize + delta).max(0) as usize
}

fn common_prefix_char_boundary(a: &str, b: &str, max_bytes: usize) -> usize {
    let limit = a.len().min(b.len()).min(max_bytes);
    let mut matched = 0usize;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca != cb {
            break;
        }
        let next = matched + ca.len_utf8();
        if next > limit {
            break;
        }
        matched = next;
    }
    matched
}

fn common_suffix_char_boundary(a: &str, b: &str) -> usize {
    let mut matched = 0usize;
    for (ca, cb) in a.chars().rev().zip(b.chars().rev()) {
        if ca != cb {
            break;
        }
        matched += ca.len_utf8();
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interactive(snippet: &str) -> SnippetSession {
        let parsed = ParsedSnippet::parse(snippet).expect("valid snippet");
        match parsed.instantiate(false) {
            SnippetInstantiation::Interactive(session) => session,
            other => panic!("expected interactive session, got {other:?}"),
        }
    }

    #[test]
    fn parses_main_thread_linked_mirror_snippet_and_syncs_edits() {
        let mut session = interactive(r"\d{3}\s+${1:PID} $1$0");
        assert_eq!(session.text(), r"\d{3}\s+PID PID");
        assert_eq!(session.active_step(), (1, 1));
        assert_eq!(session.current_selection(), 8..11);
        assert_eq!(&session.text()[session.current_selection()], "PID");
        assert_eq!(session.explicit_final_offset(), Some(15));

        // Replace selected "PID" with "1"
        let res = session.apply_text_change(r"\d{3}\s+1 PID", 9..9);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some(r"\d{3}\s+1 1".into()),
                selection: 9..9,
            }
        );
        assert_eq!(session.text(), r"\d{3}\s+1 1");
        assert_eq!(session.explicit_final_offset(), Some(11));

        // Append "234"
        let res = session.apply_text_change(r"\d{3}\s+1234 1", 12..12);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some(r"\d{3}\s+1234 1234".into()),
                selection: 12..12,
            }
        );
        assert_eq!(session.text(), r"\d{3}\s+1234 1234");
        assert_eq!(session.explicit_final_offset(), Some(17));

        // Backspace to empty and retype
        let res = session.apply_text_change(r"\d{3}\s+ 1234", 8..8);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some(r"\d{3}\s+ ".into()),
                selection: 8..8,
            }
        );
        let res = session.apply_text_change(r"\d{3}\s+99 ", 10..10);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some(r"\d{3}\s+99 99".into()),
                selection: 10..10,
            }
        );

        // Tab jumps to explicit $0 and finishes
        assert_eq!(session.next_placeholder(), SnippetNavOutcome::Finish(13));
    }

    #[test]
    fn mirror_before_placeholder_initializes_and_shifts_caret() {
        let mut session = interactive("$1 -> ${1:PID}$0");
        assert_eq!(session.text(), "PID -> PID");
        // Primary is the `${1:PID}` occurrence (7..10); mirror is `0..3`.
        assert_eq!(session.current_selection(), 7..10);

        // User replaces "PID" at 7..10 with "42" (caret at 9).
        let res = session.apply_text_change("PID -> 42", 9..9);
        // Mirror at 0..3 shrinks by 1 ("PID" -> "42"), shifting caret from 9 to 8.
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some("42 -> 42".into()),
                selection: 8..8,
            }
        );
        assert_eq!(session.text(), "42 -> 42");
        assert_eq!(session.current_selection(), 6..8);
        assert_eq!(session.explicit_final_offset(), Some(8));
    }

    #[test]
    fn out_of_order_tabstops_and_shift_tab_wrap_around() {
        let mut session = interactive("${2:second} ${1:first} ${3:third}$0");
        assert_eq!(session.text(), "second first third");
        assert_eq!(session.active_step(), (1, 3));
        assert_eq!(&session.text()[session.current_selection()], "first");

        // Shift-Tab on $1 wraps around to $3.
        let prev = session.previous_placeholder();
        assert_eq!(&session.text()[prev], "third");
        assert_eq!(session.active_step(), (3, 3));

        // Shift-Tab from $3 -> $2 -> $1.
        let prev = session.previous_placeholder();
        assert_eq!(&session.text()[prev], "second");
        assert_eq!(session.active_step(), (2, 3));
        let prev = session.previous_placeholder();
        assert_eq!(&session.text()[prev], "first");
        assert_eq!(session.active_step(), (1, 3));

        // Tab walks $1 -> $2 -> $3 -> $0.
        assert_eq!(
            session.next_placeholder(),
            SnippetNavOutcome::Jump(0..6) // "second"
        );
        assert_eq!(
            session.next_placeholder(),
            SnippetNavOutcome::Jump(13..18) // "third"
        );
        assert_eq!(session.next_placeholder(), SnippetNavOutcome::Finish(18));
    }

    #[test]
    fn nested_placeholders_support_both_stepping_into_child_and_overwriting_parent() {
        // Case 1: Keep outer placeholder, Tab into inner placeholder.
        let mut session = interactive("prefix ${1:another ${2:placeholder}} suffix$0");
        assert_eq!(session.text(), "prefix another placeholder suffix");
        assert_eq!(session.active_step(), (1, 2));
        assert_eq!(
            &session.text()[session.current_selection()],
            "another placeholder"
        );

        assert_eq!(
            session.next_placeholder(),
            SnippetNavOutcome::Jump(15..26) // "placeholder"
        );
        assert_eq!(session.active_step(), (2, 2));

        // Edit inner placeholder; parent span expands/shrinks with it.
        let res = session.apply_text_change("prefix another value suffix", 20..20);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: None,
                selection: 20..20,
            }
        );
        let prev = session.previous_placeholder();
        assert_eq!(&session.text()[prev], "another value");
        assert_eq!(
            session.next_placeholder(),
            SnippetNavOutcome::Jump(15..20) // "value"
        );
        assert_eq!(session.next_placeholder(), SnippetNavOutcome::Finish(27));

        // Case 2: Overwrite outer placeholder -> inner $2 is dropped, Tab jumps straight to $0.
        let mut session = interactive("prefix ${1:another ${2:placeholder}} suffix$0");
        let res = session.apply_text_change("prefix custom suffix", 13..13);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: None,
                selection: 13..13,
            }
        );
        assert_eq!(session.active_step(), (1, 1));
        assert_eq!(session.next_placeholder(), SnippetNavOutcome::Finish(20));
    }

    #[test]
    fn nested_placeholder_inside_mirrored_tabstop_syncs_mirror_on_inner_edit() {
        let mut session = interactive("${1:foo ${2:bar}} -> $1$0");
        assert_eq!(session.text(), "foo bar -> foo bar");

        // Step into $2 ("bar") without replacing $1.
        assert_eq!(session.next_placeholder(), SnippetNavOutcome::Jump(4..7));
        let res = session.apply_text_change("foo quux -> foo bar", 8..8);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some("foo quux -> foo quux".into()),
                selection: 8..8,
            }
        );
        assert_eq!(session.text(), "foo quux -> foo quux");
        assert_eq!(session.explicit_final_offset(), Some(20));
    }

    #[test]
    fn regex_anchors_escapes_and_balanced_braces_parse_cleanly() {
        let parsed = ParsedSnippet::parse(r"^ERROR \d{3} ${1:\d{2,4}} \$1 \\ ${2:msg}$").unwrap();
        assert_eq!(parsed.default_text(), r"^ERROR \d{3} \d{2,4} $1 \ msg$");

        let escaped_close = ParsedSnippet::parse(r"${1:a\}b}").unwrap();
        assert_eq!(escaped_close.default_text(), "a}b");

        // Empty tabstop inside character class validates cleanly via validation_regex_text.
        let char_class = ParsedSnippet::parse(r"[${1}]+").unwrap();
        assert_eq!(char_class.default_text(), "[]+");
        assert_eq!(char_class.validation_regex_text(), "[x]+");
        assert!(regex::Regex::new(&char_class.validation_regex_text()).is_ok());
    }

    #[test]
    fn rejects_invalid_snippet_syntax_and_placeholder_on_zero() {
        for bad in [
            "${0:default}",
            "${0:}",
            "${1:unclosed",
            "${1",
            "${}",
            "${abc}",
            "${1x}",
            "${1:foo $1}",
            "${1:${2:$1}}",
        ] {
            assert!(
                ParsedSnippet::parse(bad).is_err(),
                "expected parse error for invalid snippet {bad:?}"
            );
        }
    }

    #[test]
    fn handles_zero_only_plain_and_implicit_final_stop() {
        let zero_only = ParsedSnippet::parse("foo($0)bar").unwrap();
        assert!(zero_only.has_tabstops());
        assert!(!zero_only.has_interactive_tabstops());
        assert_eq!(
            zero_only.instantiate(false),
            SnippetInstantiation::FinalCursorOnly {
                text: "foo()bar".into(),
                final_offset: 4,
            }
        );

        let braced_zero = ParsedSnippet::parse("foo(${0})bar").unwrap();
        assert_eq!(
            braced_zero.instantiate(false),
            SnippetInstantiation::FinalCursorOnly {
                text: "foo()bar".into(),
                final_offset: 4,
            }
        );

        let plain = ParsedSnippet::parse("error|warn").unwrap();
        assert!(!plain.has_tabstops());
        assert_eq!(
            plain.instantiate(false),
            SnippetInstantiation::Plain {
                text: "error|warn".into(),
            }
        );

        // Implicit $0 when omitted: explicit_final_offset is None, final_offset is end of snippet.
        let implicit = interactive("id=${1:123}!");
        assert_eq!(implicit.explicit_final_offset(), None);
        assert_eq!(implicit.final_offset(), 7);
    }

    #[test]
    fn handles_unicode_placeholders_and_mirrors_safely() {
        let mut session = interactive("user=${1:שלום} echo=$1$0");
        assert_eq!(session.text(), "user=שלום echo=שלום");
        let sel = session.current_selection();
        assert_eq!(&session.text()[sel.clone()], "שלום");

        let replaced = "user=🔥🚀 echo=שלום";
        let caret = "user=🔥🚀".len();
        let res = session.apply_text_change(replaced, caret..caret);
        assert_eq!(
            res,
            SnippetEditOutcome::Updated {
                synced_text: Some("user=🔥🚀 echo=🔥🚀".into()),
                selection: caret..caret,
            }
        );
        assert_eq!(session.text(), "user=🔥🚀 echo=🔥🚀");
    }

    #[test]
    fn edit_outside_active_span_exits_snippet_mode() {
        let mut session = interactive(r"\d{3}\s+${1:PID} $1$0");
        let res = session.apply_text_change(r"X\d{3}\s+PID PID", 1..1);
        assert_eq!(res, SnippetEditOutcome::Exit);
    }

    #[test]
    fn preview_highlights_placeholders_and_shows_empty_tabstop_tokens() {
        let linked = ParsedSnippet::parse(r"\d{3}\s+${1:PID} $1$0").unwrap();
        let preview = linked.preview();
        assert_eq!(preview.text, r"\d{3}\s+PID PID");
        let spans: Vec<&str> = preview
            .highlight_ranges
            .iter()
            .map(|r| &preview.text[r.clone()])
            .collect();
        assert_eq!(spans, vec!["PID", "PID"]);

        let empty_stop = ParsedSnippet::parse("port=$1 host=${2:localhost}").unwrap();
        let preview = empty_stop.preview();
        assert_eq!(preview.text, "port=$1 host=localhost");
        let spans: Vec<&str> = preview
            .highlight_ranges
            .iter()
            .map(|r| &preview.text[r.clone()])
            .collect();
        assert_eq!(spans, vec!["$1", "localhost"]);
    }

    #[test]
    fn instantiate_with_wrapper_escapes_literal_snippets_and_shifts_spans() {
        let parsed = ParsedSnippet::parse("host=[${1:a.b}] -> $1$0").unwrap();
        let SnippetInstantiation::Interactive(session) =
            parsed.instantiate_with_wrapper("ERR|(?-i:", ")", true)
        else {
            panic!("expected interactive snippet");
        };
        assert_eq!(session.text(), r"ERR|(?-i:host=\[a\.b\] \-> a\.b)");
        assert_eq!(&session.text()[session.current_selection()], r"a\.b");
        // Final $0 lands right before the closing `)` wrapper.
        assert_eq!(
            session.explicit_final_offset(),
            Some(session.text().len() - 1)
        );
    }
}

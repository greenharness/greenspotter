//! The TypeScript import graph of a repository (ADR-0056): files as nodes,
//! `import` and `export … from` declarations as edges, resolved the way
//! `tsconfig.json` resolves them. A literal dynamic `import("x")` is an edge
//! that layers and `only_in` read and cycles do not.

mod config;
mod files;
mod jsonc;
mod resolve;
mod scan;

use std::collections::BTreeSet;
use std::path::Path;

use crate::check::Finding;
use crate::coverage::Failure;

use super::cycles::{self, Edges};
use super::{
    cycle_detail, finding, Request, Scope, Sources, CYCLE_RULE, DEPENDENCY_RULE, INTERFACE_RULE,
    SLICE_RULE,
};
use config::Config;
use greenspotter::contract::{Place, SliceUnit};
use resolve::{Resolution, Resolver};
use scan::{Form, Import};

/// What an edge leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    File(String),
    /// A bare package specifier, kept for `only_in`.
    External(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Edge {
    from: String,
    target: Target,
    form: Form,
    offset: usize,
    specifier: String,
}

/// An `export * from "…"` written in a node, whatever its module resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StarExport {
    file: String,
    offset: usize,
    specifier: String,
}

/// Something the graph could not follow: where it was written, if it was
/// written in a file, and what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Warning {
    place: Option<(String, usize)>,
    /// Read from a tsconfig: shown only when a tsconfig is among the checked
    /// files.
    from_config: bool,
    text: String,
}

#[derive(Debug, Default)]
struct TypeScriptGraph {
    nodes: Vec<String>,
    edges: Vec<Edge>,
    stars: Vec<StarExport>,
    warnings: Vec<Warning>,
}

impl TypeScriptGraph {
    /// Resolves `imports` among `nodes`. `exists_on_disk` answers for files
    /// that are not nodes.
    fn build(
        nodes: &[String],
        imports: &[Import],
        config: &Config,
        exists_on_disk: &dyn Fn(&str) -> bool,
    ) -> TypeScriptGraph {
        let known: BTreeSet<String> = nodes.iter().cloned().collect();
        let resolver = Resolver {
            config,
            nodes: &known,
        };
        let mut graph = TypeScriptGraph {
            nodes: nodes.to_vec(),
            ..TypeScriptGraph::default()
        };
        for import in imports.iter().filter(|import| known.contains(&import.file)) {
            if import.star {
                graph.stars.push(StarExport {
                    file: import.file.clone(),
                    offset: import.offset,
                    specifier: import.specifier.clone(),
                });
            }
            let target = match resolver.resolve(&import.file, &import.specifier, exists_on_disk) {
                Resolution::File(file) => Target::File(file),
                Resolution::External(package) => Target::External(package),
                Resolution::Left => continue,
                Resolution::Unresolved => {
                    graph.warnings.push(Warning {
                        place: Some((import.file.clone(), import.offset)),
                        from_config: false,
                        text: format!("cannot resolve `{}`", import.specifier),
                    });
                    continue;
                }
            };
            graph.edges.push(Edge {
                from: import.file.clone(),
                target,
                form: import.form,
                offset: import.offset,
                specifier: import.specifier.clone(),
            });
        }
        graph
    }

    /// File-level edges that count for cycles: static ones between two
    /// different files.
    fn cycle_edges(&self) -> Edges {
        let mut edges = Edges::new();
        for edge in &self.edges {
            let Target::File(to) = &edge.target else {
                continue;
            };
            if edge.form == Form::Static && *to != edge.from {
                edges
                    .entry((edge.from.clone(), to.clone()))
                    .or_default()
                    .insert((edge.from.clone(), edge.offset, edge.specifier.clone()));
            }
        }
        edges
    }
}

/// The graph of the repository under `root`.
fn graph_of(program: &str, root: &Path, named: &[String]) -> Result<TypeScriptGraph, Failure> {
    let nodes = files::nodes(root, named)?;
    if nodes.is_empty() {
        return Ok(TypeScriptGraph::default());
    }
    let imports = scan::scan(program, root, &nodes)?;
    let (config, notes) = config::load(root);
    let mut graph =
        TypeScriptGraph::build(&nodes, &imports, &config, &|path| root.join(path).is_file());
    graph.warnings.extend(notes.into_iter().map(|text| Warning {
        place: None,
        from_config: true,
        text,
    }));
    graph
        .warnings
        .extend(config.missing_root_dirs.iter().map(|root| Warning {
            place: None,
            from_config: false,
            text: format!(
                "tsconfig rootDirs entry `{root}` is not a directory; \
                 imports that can only resolve there are left out"
            ),
        }));
    Ok(graph)
}

/// Warnings printed before the count line: this many, then `+N more`.
const WARNINGS_SHOWN: usize = 5;

/// The contract findings of the TypeScript graph: layers, `only_in` and
/// cycles among files.
pub(super) fn findings(request: &Request) -> Result<Vec<Finding>, Failure> {
    let contract = request.contract;
    let selected = |rule: &str| request.rule.is_none_or(|wanted| wanted == rule);
    let layers =
        selected(DEPENDENCY_RULE) && contract.layers.iter().any(|layer| !layer.paths.is_empty());
    let packages =
        selected(INTERFACE_RULE) && contract.only_in.iter().any(|list| !list.imports.is_empty());
    let slices = selected(SLICE_RULE) && !contract.slices.is_empty();
    let cycles = contract.check_cycles && selected(CYCLE_RULE);
    if !(layers || packages || cycles || slices) {
        return Ok(Vec::new());
    }
    let graph = graph_of(request.ast_grep, Path::new("."), request.checked)?;
    let checked: BTreeSet<String> = request
        .checked
        .iter()
        .map(|path| super::clean(path))
        .collect();
    let wanted =
        |file: &str| request.typescript_scope == Scope::Everything || checked.contains(file);
    let mut sources = Sources::default();
    let mut shown = Vec::new();
    let tsconfig_checked = request.tsconfig_checked;
    for warning in graph
        .warnings
        .iter()
        .filter(|warning| match &warning.place {
            Some((file, _)) => wanted(file),
            None => tsconfig_checked || !warning.from_config,
        })
    {
        let place = match &warning.place {
            Some((file, offset)) => format!("{file}:{}: ", sources.line(file, *offset)?),
            None => String::new(),
        };
        shown.push(format!("greenspotter: warning: {place}{}", warning.text));
    }
    for line in shown.iter().take(WARNINGS_SHOWN) {
        eprintln!("{line}");
    }
    if shown.len() > WARNINGS_SHOWN {
        eprintln!(
            "greenspotter: warning: +{} more",
            shown.len() - WARNINGS_SHOWN
        );
    }
    let mut findings = Vec::new();
    // Every node is placed, with no early exit, so that a file claimed by a
    // slice and by `shared` is an error whichever rule got the run past the early return.
    for unit in &contract.slices {
        let mut in_a_slice = false;
        for node in &graph.nodes {
            in_a_slice |= matches!(unit.place_of(node, contract.file())?, Place::Slice(_));
        }
        if !in_a_slice {
            eprintln!(
                "greenspotter: warning: {}:{}: slices `root` `{}` matches no file of the graph; \
                 nothing is judged for it",
                contract.file(),
                unit.root.line,
                unit.root.text
            );
        }
    }
    if layers {
        for node in &graph.nodes {
            contract
                .layer_index_of_path(node)
                .map_err(|cause| Failure::CouldNotRun(cause.to_string()))?;
        }
        findings.extend(layer_findings(request, &graph, &wanted, &mut sources)?);
    }
    if packages {
        findings.extend(package_findings(request, &graph, &wanted, &mut sources)?);
    }
    if cycles {
        findings.extend(cycle_findings(&graph, &wanted, &mut sources)?);
    }
    if slices {
        for unit in &contract.slices {
            findings.extend(slice_findings(
                request,
                unit,
                &graph,
                &wanted,
                &mut sources,
            )?);
        }
    }
    if cycles {
        for unit in &contract.slices {
            findings.extend(slice_cycle_findings(
                request,
                unit,
                &graph,
                &wanted,
                &mut sources,
            )?);
        }
    }
    Ok(findings)
}

/// What a file is, as a message names it.
fn place_text(place: &Place) -> String {
    match place {
        Place::Slice(dir) => format!("slice `{dir}`"),
        Place::Shared => "shared".to_string(),
        Place::Root => "outside every slice".to_string(),
    }
}

/// `architecture.slice-isolation` findings of one `[[architecture.slices]]`
/// unit: a slice importing a peer's file that is not an entry, or a file in
/// neither a slice nor `shared` that `handles` does not list; shared code
/// importing a slice, or such a file; an `export *` or `export type *` in an
/// entry file. Every import form counts, a type-only
/// one included.
fn slice_findings(
    request: &Request,
    unit: &SliceUnit,
    graph: &TypeScriptGraph,
    wanted: &dyn Fn(&str) -> bool,
    sources: &mut Sources,
) -> Result<Vec<Finding>, Failure> {
    let file = request.contract.file();
    let place_of = |path: &str| unit.place_of(path, file).map_err(Failure::from);
    let entries = if unit.entry.is_empty() {
        "none declared".to_string()
    } else {
        unit.entry
            .iter()
            .map(|entry| format!("`{}`", entry.text))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut findings = Vec::new();
    for star in graph.stars.iter().filter(|star| wanted(&star.file)) {
        let Place::Slice(dir) = place_of(&star.file)? else {
            continue;
        };
        if !unit.is_entry(&dir, &star.file) {
            continue;
        }
        let detail = format!(
            "entry `{}` of slice `{dir}` re-exports `{}` with `export *` or \
             `export type *`; an entry names what it exports (`export {{ … }} from`, or \
             `export type {{ … }} from` for types); \
             slices unit at {file}:{}",
            star.file, star.specifier, unit.line,
        );
        findings.push(finding(
            SLICE_RULE,
            &star.file,
            star.offset,
            detail,
            sources,
        )?);
    }
    for edge in graph.edges.iter().filter(|edge| wanted(&edge.from)) {
        let Target::File(to) = &edge.target else {
            continue;
        };
        let from_place = place_of(&edge.from)?;
        let to_place = place_of(to)?;
        let because = match (&from_place, &to_place) {
            (Place::Root, _) | (_, Place::Shared) => continue,
            (Place::Slice(from_dir), Place::Slice(to_dir)) => {
                if from_dir == to_dir || unit.is_entry(to_dir, to) {
                    continue;
                }
                format!(
                    "which is not an entry of `{}`; a slice imports another only through \
                     its entry (entries: {entries})",
                    to_dir
                )
            }
            (Place::Shared, Place::Slice(_)) => "and shared code imports no slice".to_string(),
            (_, Place::Root) => {
                if unit.handles_path(to) {
                    continue;
                }
                "which is in no slice and not in `shared`; only a file listed in `handles` \
                 may be imported from there"
                    .to_string()
            }
        };
        let detail = format!(
            "`{}` ({}) imports `{}` from `{to}` ({}), {because}; \
             slices unit at {file}:{}",
            edge.from,
            place_text(&from_place),
            edge.specifier,
            place_text(&to_place),
            unit.line,
        );
        findings.push(finding(
            SLICE_RULE,
            &edge.from,
            edge.offset,
            detail,
            sources,
        )?);
    }
    Ok(findings)
}

/// `components.acyclic-dependencies` findings for cycles among the slices of
/// one unit: static imports from a file of one slice into a file of another,
/// folded to the slices.
fn slice_cycle_findings(
    request: &Request,
    unit: &SliceUnit,
    graph: &TypeScriptGraph,
    wanted: &dyn Fn(&str) -> bool,
    sources: &mut Sources,
) -> Result<Vec<Finding>, Failure> {
    let file = request.contract.file();
    let mut edges = Edges::new();
    for edge in &graph.edges {
        let Target::File(to) = &edge.target else {
            continue;
        };
        if edge.form != Form::Static {
            continue;
        }
        let place = |path: &str| unit.place_of(path, file).map_err(Failure::from);
        if let (Place::Slice(from), Place::Slice(to)) = (place(&edge.from)?, place(to)?) {
            if from != to {
                edges.entry((from, to)).or_default().insert((
                    edge.from.clone(),
                    edge.offset,
                    edge.specifier.clone(),
                ));
            }
        }
    }
    let mut findings = Vec::new();
    for component in cycles::components(&edges) {
        let detail = cycle_detail(
            "these slices import each other:".to_string(),
            &component,
            sources,
        )?;
        for sites in component.edges.values() {
            let mut files = BTreeSet::new();
            for (path, offset, _) in sites {
                if wanted(path) && files.insert(path.as_str()) {
                    findings.push(finding(CYCLE_RULE, path, *offset, detail.clone(), sources)?);
                }
            }
        }
    }
    Ok(findings)
}

/// `architecture.dependency-rule` findings: a file importing a file of a
/// later layer.
fn layer_findings(
    request: &Request,
    graph: &TypeScriptGraph,
    wanted: &dyn Fn(&str) -> bool,
    sources: &mut Sources,
) -> Result<Vec<Finding>, Failure> {
    let contract = request.contract;
    let layer_of = |file: &str| {
        contract
            .layer_index_of_path(file)
            .map_err(|cause| Failure::CouldNotRun(cause.to_string()))
    };
    let mut findings = Vec::new();
    for edge in graph.edges.iter().filter(|edge| wanted(&edge.from)) {
        let Target::File(to) = &edge.target else {
            continue;
        };
        let (Some(from_index), Some(to_index)) = (layer_of(&edge.from)?, layer_of(to)?) else {
            continue;
        };
        if to_index <= from_index {
            continue;
        }
        let (from_layer, to_layer) = (&contract.layers[from_index], &contract.layers[to_index]);
        let file = contract.file();
        let detail = format!(
            "`{}` (layer `{}`) imports `{}` from `{to}` (layer `{}`); a layer may \
             import only itself and the layers before it, and `{}` is declared \
             after `{}` at {file}:{}",
            edge.from,
            from_layer.name,
            edge.specifier,
            to_layer.name,
            to_layer.name,
            from_layer.name,
            to_layer.line,
        );
        findings.push(finding(
            DEPENDENCY_RULE,
            &edge.from,
            edge.offset,
            detail,
            sources,
        )?);
    }
    Ok(findings)
}

/// `boundaries.own-the-interface` findings: a listed package imported from a
/// file outside the entry's `paths`.
fn package_findings(
    request: &Request,
    graph: &TypeScriptGraph,
    wanted: &dyn Fn(&str) -> bool,
    sources: &mut Sources,
) -> Result<Vec<Finding>, Failure> {
    let mut findings = Vec::new();
    for edge in graph.edges.iter().filter(|edge| wanted(&edge.from)) {
        let Target::External(specifier) = &edge.target else {
            continue;
        };
        for list in &request.contract.only_in {
            if list.paths.is_empty()
                || !list.covers_package(specifier)
                || list.allows_path(&edge.from)
            {
                continue;
            }
            let allowed = list
                .paths
                .iter()
                .map(|entry| entry.text.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let file = request.contract.file();
            let detail = format!(
                "`{specifier}` is imported in `{}`, outside {allowed} where the \
                 `only_in` entry at {file}:{} allows it",
                edge.from, list.line,
            );
            findings.push(finding(
                INTERFACE_RULE,
                &edge.from,
                edge.offset,
                detail,
                sources,
            )?);
        }
    }
    Ok(findings)
}

/// `components.acyclic-dependencies` findings for cycles among files.
fn cycle_findings(
    graph: &TypeScriptGraph,
    wanted: &dyn Fn(&str) -> bool,
    sources: &mut Sources,
) -> Result<Vec<Finding>, Failure> {
    let mut findings = Vec::new();
    for component in cycles::components(&graph.cycle_edges()) {
        let detail = cycle_detail(
            "these files import each other:".to_string(),
            &component,
            sources,
        )?;
        for sites in component.edges.values() {
            let mut files = BTreeSet::new();
            for (file, offset, _) in sites {
                if wanted(file) && files.insert(file.as_str()) {
                    findings.push(finding(CYCLE_RULE, file, *offset, detail.clone(), sources)?);
                }
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(file: &str, specifier: &str, form: Form) -> Import {
        Import {
            file: file.to_string(),
            offset: 0,
            specifier: specifier.to_string(),
            form,
            star: false,
        }
    }

    fn nodes(files: &[&str]) -> Vec<String> {
        files.iter().map(|file| (*file).to_string()).collect()
    }

    #[test]
    fn a_dynamic_import_is_an_edge_but_not_a_cycle_edge() {
        let graph = TypeScriptGraph::build(
            &nodes(&["a.ts", "b.ts"]),
            &[
                import("a.ts", "./b", Form::Dynamic),
                import("b.ts", "./a", Form::Static),
            ],
            &Config::default(),
            &|_| false,
        );
        assert_eq!(graph.edges.len(), 2);
        assert_eq!(graph.edges[0].form, Form::Dynamic);
        let cycle_edges = graph.cycle_edges();
        assert_eq!(
            cycle_edges.keys().collect::<Vec<_>>(),
            [&("b.ts".to_string(), "a.ts".to_string())]
        );
        assert!(cycles::components(&cycle_edges).is_empty());
    }

    #[test]
    fn packages_are_kept_and_unresolved_imports_warn_once() {
        let graph = TypeScriptGraph::build(
            &nodes(&["a.ts"]),
            &[
                import("a.ts", "effect", Form::Static),
                import("a.ts", "./gone", Form::Static),
                import("a.ts", "./styles.css", Form::Static),
                import("ignored.ts", "./a", Form::Static),
            ],
            &Config::default(),
            &|_| false,
        );
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(
            graph.edges[0].target,
            Target::External("effect".to_string())
        );
        assert_eq!(graph.warnings.len(), 1);
        assert_eq!(graph.warnings[0].text, "cannot resolve `./gone`");
    }

    #[test]
    fn a_ring_between_two_files_is_one_component() {
        let graph = TypeScriptGraph::build(
            &nodes(&["a.ts", "b.ts"]),
            &[
                import("a.ts", "./b", Form::Static),
                import("b.ts", "./a.js", Form::Static),
            ],
            &Config::default(),
            &|_| false,
        );
        let found = cycles::components(&graph.cycle_edges());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].members, ["a.ts", "b.ts"]);
        assert_eq!(found[0].cycles, [["a.ts", "b.ts", "a.ts"]]);
    }
}

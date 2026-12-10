use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use crate::builder::recipe::Recipe;
use crate::builder::store::Store;

/// The recipes of a project, with every property the scheduler needs:
/// the inputs resolved to absolute host paths, the content-addressed
/// build hash and store output path, the outputs of its dependencies
/// (mounted into the build), and whether the output is already in the
/// store.
#[derive(Debug, Clone)]
pub struct PlannedRecipe {
    pub recipe: Recipe,
    /// The recipe's inputs resolved to absolute host paths.
    pub inputs: Vec<String>,
    pub build_hash: String,
    pub output_path: PathBuf,
    /// Each dependency, by recipe name, with its store output path.
    pub dependencies: Vec<(String, PathBuf)>,
    /// The output path already exists in the store: the recipe is a
    /// cache hit and its build is skipped.
    pub up_to_date: bool,
}

/// Load the recipes of a project file (see `Recipe::all_from_file`)
/// and check they form a usable graph.
pub fn load(path: &str) -> Result<Vec<Recipe>> {
    let recipes = Recipe::all_from_file(path)?;
    validate(&recipes)?;
    Ok(recipes)
}

/// Reject projects whose recipes cannot be scheduled or whose store
/// paths and mount points cannot be built: names must be unique,
/// non-empty, free of path separators and not `.` or `..` (they name
/// the store output directory and the dependency mount point, where
/// `..` would shadow the container store root), and `depends_on` must
/// name existing recipes, at most once each.
fn validate(recipes: &[Recipe]) -> Result<()> {
    let mut names: HashMap<&str, ()> = HashMap::with_capacity(recipes.len());
    for recipe in recipes {
        if recipe.name.is_empty()
            || recipe.name.contains('/')
            || recipe.name == "."
            || recipe.name == ".."
        {
            return Err(anyhow!(
                "recipe name {:?} is not usable: names must be non-empty, not '.' or '..', and contain no path separator, as they name the store output directory and the dependency mount point",
                recipe.name
            ));
        }
        if names.insert(recipe.name.as_str(), ()).is_some() {
            return Err(anyhow!(
                "two recipes are named {}: recipe names must be unique",
                recipe.name
            ));
        }
    }
    for recipe in recipes {
        let mut deps: HashMap<&str, ()> = HashMap::new();
        for dep in &recipe.depends_on {
            if !names.contains_key(dep.as_str()) {
                return Err(anyhow!(
                    "recipe {} depends on unknown recipe {}",
                    recipe.name,
                    dep
                ));
            }
            if deps.insert(dep.as_str(), ()).is_some() {
                return Err(anyhow!(
                    "recipe {} depends on {} twice: list each dependency once",
                    recipe.name,
                    dep
                ));
            }
        }
    }
    Ok(())
}

/// The state of a recipe in the topological sort.
#[derive(Clone, Copy, PartialEq)]
enum Visit {
    Unvisited,
    InProgress,
    Done,
}

/// Topologically sort recipes by their dependencies: every recipe
/// comes after all of its dependencies. The order is deterministic:
/// recipes are visited in file order, depth-first.
///
/// A cycle is rejected with an error naming it, e.g.
/// "dependency cycle: a -> b -> a".
pub fn toposort(recipes: &[Recipe]) -> Result<Vec<usize>> {
    let index_by_name: HashMap<&str, usize> = recipes
        .iter()
        .enumerate()
        .map(|(index, recipe)| (recipe.name.as_str(), index))
        .collect();
    let mut order = Vec::with_capacity(recipes.len());
    let mut state = vec![Visit::Unvisited; recipes.len()];
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..recipes.len() {
        visit(recipes, &index_by_name, &mut state, start, &mut stack, &mut order)?;
    }
    Ok(order)
}

/// Depth-first visit of one recipe: its dependencies first, then
/// itself. A dependency that is `InProgress` is on the current stack,
/// so following it closed a cycle: name it from the stack.
fn visit(
    recipes: &[Recipe],
    index_by_name: &HashMap<&str, usize>,
    state: &mut [Visit],
    index: usize,
    stack: &mut Vec<usize>,
    order: &mut Vec<usize>,
) -> Result<()> {
    match state[index] {
        Visit::Done => return Ok(()),
        Visit::InProgress => {
            let position = stack
                .iter()
                .position(|&visited| visited == index)
                .expect("a recipe in progress is on the stack");
            let cycle: Vec<&str> = stack[position..]
                .iter()
                .map(|&visited| recipes[visited].name.as_str())
                .chain([recipes[index].name.as_str()])
                .collect();
            return Err(anyhow!("dependency cycle: {}", cycle.join(" -> ")));
        }
        Visit::Unvisited => {}
    }
    state[index] = Visit::InProgress;
    stack.push(index);
    for dep in &recipes[index].depends_on {
        let dep_index = *index_by_name
            .get(dep.as_str())
            .expect("dependencies were validated");
        visit(recipes, index_by_name, state, dep_index, stack, order)?;
    }
    stack.pop();
    state[index] = Visit::Done;
    order.push(index);
    Ok(())
}

/// Plan the build graph: sort the recipes topologically, resolve
/// their inputs, then compute each recipe's build hash and output
/// path. A recipe's hash folds the build hashes of its dependencies,
/// so recipes are planned in dependency order and every dependency's
/// hash is known when its consumers are planned.
///
/// The plan is pure host-side work: no container runs, so a broken
/// recipe, a cycle, or an input escaping the project root fails
/// before any image is pulled. A recipe whose output path already
/// exists in the store is marked `up_to_date`.
pub fn plan(recipes: &[Recipe], store: &Store, project_root: &Path) -> Result<Vec<PlannedRecipe>> {
    validate(recipes)?;
    let order = toposort(recipes)?;
    let mut planned_by_name: HashMap<String, (String, PathBuf)> = HashMap::with_capacity(recipes.len());
    let mut planned: Vec<PlannedRecipe> = Vec::with_capacity(recipes.len());
    for index in order {
        let recipe = &recipes[index];
        // Resolve relative inputs against the project root before
        // hashing and mounting: the recipe hash covers the inputs as
        // written, the input hash covers the resolved contents.
        let inputs = recipe.resolve_inputs(project_root)?;
        let mut dependency_hashes = Vec::with_capacity(recipe.depends_on.len());
        let mut dependencies = Vec::with_capacity(recipe.depends_on.len());
        for dep in &recipe.depends_on {
            let (build_hash, output_path) = planned_by_name
                .get(dep)
                .expect("dependencies precede consumers");
            dependency_hashes.push(build_hash.clone());
            dependencies.push((dep.clone(), output_path.clone()));
        }
        let build_hash = Store::build_hash_with_dependencies(recipe, &inputs, &dependency_hashes)?;
        let output_path = store.output_path(&build_hash, &recipe.name);
        let up_to_date = output_path.exists();
        planned_by_name.insert(recipe.name.clone(), (build_hash.clone(), output_path.clone()));
        planned.push(PlannedRecipe {
            recipe: recipe.clone(),
            inputs,
            build_hash,
            output_path,
            dependencies,
            up_to_date,
        });
    }
    Ok(planned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn recipe(name: &str, depends_on: &[&str]) -> Recipe {
        Recipe {
            name: name.to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
            depends_on: depends_on.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Where a recipe landed in a toposort result, by name.
    fn position(order: &[usize], recipes: &[Recipe], name: &str) -> usize {
        order
            .iter()
            .position(|&index| recipes[index].name == name)
            .expect("every recipe is sorted exactly once")
    }

    #[test]
    fn toposort_places_dependencies_first() {
        let recipes = vec![
            recipe("world", &["hello"]),
            recipe("hello", &[]),
            recipe("standalone", &[]),
        ];
        let order = toposort(&recipes).expect("acyclic graph sorts");
        assert!(position(&order, &recipes, "hello") < position(&order, &recipes, "world"));
        // Independent recipes are still all present.
        assert_eq!(order.len(), 3);
    }

    #[test]
    fn toposort_is_deterministic() {
        let recipes = vec![
            recipe("b", &["a"]),
            recipe("c", &["a"]),
            recipe("a", &[]),
        ];
        let first = toposort(&recipes).unwrap();
        let second = toposort(&recipes).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn toposort_rejects_a_cycle_naming_it() {
        let recipes = vec![
            recipe("a", &["b"]),
            recipe("b", &["c"]),
            recipe("c", &["a"]),
        ];
        let err = toposort(&recipes).expect_err("cyclic graph is rejected");
        assert!(err.to_string().contains("dependency cycle"));
        assert!(err.to_string().contains("a -> b -> c -> a"));
    }

    #[test]
    fn toposort_rejects_a_self_cycle_naming_it() {
        let recipes = vec![recipe("a", &["a"])];
        let err = toposort(&recipes).expect_err("self cycle is rejected");
        assert!(err.to_string().contains("dependency cycle"));
        assert!(err.to_string().contains("a -> a"));
    }

    #[test]
    fn validate_rejects_duplicate_names() {
        let recipes = vec![recipe("hello", &[]), recipe("hello", &[])];
        let err = validate(&recipes).expect_err("duplicate names are rejected");
        assert!(err.to_string().contains("hello"));
        assert!(err.to_string().contains("unique"));
    }

    #[test]
    fn validate_rejects_empty_and_pathy_names() {
        for name in ["", "hello/world", ".", ".."] {
            let recipes = vec![recipe(name, &[])];
            let err = validate(&recipes).expect_err("unusable names are rejected");
            assert!(
                err.to_string().contains("no path separator") || err.to_string().contains("'..'"),
                "unexpected error for {name:?}: {err}"
            );
        }
    }

    #[test]
    fn validate_rejects_unknown_dependencies() {
        let recipes = vec![recipe("world", &["hello"])];
        let err = validate(&recipes).expect_err("unknown dependencies are rejected");
        assert!(err.to_string().contains("world"));
        assert!(err.to_string().contains("hello"));
    }

    #[test]
    fn validate_rejects_a_dependency_listed_twice() {
        let recipes = vec![recipe("hello", &[]), recipe("world", &["hello", "hello"])];
        let err = validate(&recipes).expect_err("duplicate dependencies are rejected");
        assert!(err.to_string().contains("twice"));
    }

    #[test]
    fn validate_accepts_a_dag() {
        let recipes = vec![
            recipe("hello", &[]),
            recipe("lib", &["hello"]),
            recipe("world", &["hello", "lib"]),
        ];
        validate(&recipes).expect("a DAG validates");
    }

    /// Create a fresh temp directory for one test.
    fn temp_dir_for(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ncbuild-graph-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    fn store_in(dir: &Path) -> Store {
        Store {
            store_path: dir.join("store").to_str().unwrap().to_string(),
        }
    }

    fn recipes_with_input(dir: &Path) -> Vec<Recipe> {
        // hello reads an input; world depends on hello.
        std::fs::write(dir.join("input.txt"), b"one").unwrap();
        vec![
            Recipe {
                name: "hello".to_string(),
                build_docker_image: "alpine".to_string(),
                inputs: vec![dir.join("input.txt").to_str().unwrap().to_string()],
                executable: "/bin/sh".to_string(),
                args: Vec::new(),
                runner: None,
                depends_on: Vec::new(),
            },
            recipe("world", &["hello"]),
        ]
    }

    #[test]
    fn plan_wires_dependency_outputs_and_hashes() {
        let dir = temp_dir_for("plan-wiring");
        let recipes = recipes_with_input(&dir);
        let planned = plan(&recipes, &store_in(&dir), Path::new("/")).expect("plan computes");

        // Dependency order: hello before world.
        assert_eq!(planned[0].recipe.name, "hello");
        assert_eq!(planned[1].recipe.name, "world");
        // The consumer's dependency output is the dependency's own
        // planned path, and its hash folds the dependency's hash.
        assert_eq!(planned[1].dependencies.len(), 1);
        assert_eq!(planned[1].dependencies[0].0, "hello");
        assert_eq!(planned[1].dependencies[0].1, planned[0].output_path);
        let expected = Store::build_hash_with_dependencies(&recipes[1], &recipes[1].inputs, &[planned[0].build_hash.clone()])
            .unwrap();
        assert_eq!(planned[1].build_hash, expected);
        // Nothing is built yet: no output exists.
        assert!(!planned[0].up_to_date);
        assert!(!planned[1].up_to_date);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plan_marks_existing_outputs_up_to_date() {
        let dir = temp_dir_for("plan-cache-hit");
        let store = store_in(&dir);
        let recipes = recipes_with_input(&dir);
        // A previous build of hello left its output in the store.
        let first = plan(&recipes, &store, Path::new("/")).expect("plan computes");
        std::fs::create_dir_all(&first[0].output_path).unwrap();
        let second = plan(&recipes, &store, Path::new("/")).expect("plan computes");
        assert!(second[0].up_to_date);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plan_changes_consumer_hash_when_a_dependency_input_changes() {
        // The consumer never declares the dependency's input, so only
        // the folded dependency hash can carry the change to its path.
        let dir = temp_dir_for("plan-transitive");
        let store = store_in(&dir);
        let recipes = recipes_with_input(&dir);
        let first = plan(&recipes, &store, Path::new("/")).expect("plan computes");
        std::fs::write(dir.join("input.txt"), b"two").unwrap();
        let second = plan(&recipes, &store, Path::new("/")).expect("plan computes");
        assert_ne!(first[0].build_hash, second[0].build_hash);
        assert_ne!(first[1].build_hash, second[1].build_hash);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plan_rejects_cycles() {
        let recipes = vec![recipe("a", &["b"]), recipe("b", &["a"])];
        let err = plan(&recipes, &store_in(Path::new("/store")), Path::new("/")).expect_err("cycle is rejected");
        assert!(err.to_string().contains("a -> b -> a"));
    }
}

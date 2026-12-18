use crate::files::IndexedFile;
use crate::script::script_tag;
use crate::{Db, GlobFilterCheckMode, IncludeResult};
use ruff_db::diagnostic::{Diagnostic, DiagnosticId, Severity};
use ruff_db::files::system_path_to_file;
use ruff_db::system::walk_directory::{
    self, DirectoryEntry, ErrorKind, WalkDirectoryBuilder, WalkState,
};
use ruff_db::system::{SystemPath, SystemPathBuf, deduplicate_nested_paths};
use std::collections::BTreeSet;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::OnceLock;
use thiserror::Error;

pub(crate) struct ProjectFilesWalker {
    /// If set, the walker only visits paths that lead to one of these paths.
    ///
    /// Otherwise, the visitor walks all paths recursively, except paths that are excluded or
    /// not included by the project.
    incremental_paths: Option<BTreeSet<SystemPathBuf>>,
}

impl ProjectFilesWalker {
    pub(crate) fn full() -> Self {
        Self {
            incremental_paths: None,
        }
    }

    /// Creates a walker for indexing newly added project files incrementally.
    pub(crate) fn incremental(paths: impl IntoIterator<Item = SystemPathBuf>) -> Self {
        Self {
            incremental_paths: Some(deduplicate_nested_paths(paths).collect()),
        }
    }

    /// Walks the project paths and collects the paths of all files that
    /// are included in the project.
    ///
    /// The file-walk callback uses a cloned database. Salsa queries called inside it do not
    /// record dependencies for the query that started the walk.
    ///
    /// [`crate::Project::files`] instead depends on the project's `file_set` input, which
    /// [`crate::ProjectDatabase::apply_changes`] updates when file or script membership changes.
    /// Queries that read the collected files' contents record those dependencies themselves.
    pub(crate) fn collect_vec(self, db: &dyn Db) -> (Vec<IndexedFile>, Vec<Diagnostic>) {
        let project = db.project();
        let root_paths = project.included_paths_or_root(db);

        let walker = if let Some(incremental_paths) = &self.incremental_paths {
            if incremental_paths.is_empty() {
                return (Vec::new(), Vec::new());
            }

            create_walker_builder(
                db,
                root_paths.iter().filter(|root| {
                    should_visit_incremental_path(root.as_path(), incremental_paths)
                }),
            )
        } else {
            create_walker_builder(db, root_paths)
        };

        let Some(walker) = walker else {
            return (Vec::new(), Vec::new());
        };

        // The walker starts at the check paths, so every entry is already under one.
        // Resolve the filters here so workers can share them without sharing the database.
        let src = project.settings(db).src();
        let filter = &src.files;
        let exclude_scripts = src.exclude_scripts;
        let force_exclude = project.force_exclude(db);
        let files = std::sync::Mutex::new(Vec::new());
        let diagnostics = std::sync::Mutex::new(Vec::new());
        let cancellation = OnceLock::new();

        walker.run(|| {
            let db = Db::dyn_clone(db);
            let incremental_paths = &self.incremental_paths;
            let files = &files;
            let diagnostics = &diagnostics;
            let cancellation = &cancellation;

            // The memory walker runs on the caller's thread, where a different database may
            // already be attached. The caller tracks the file-set input, not this visitor's reads.
            let visit = move |entry: Result<DirectoryEntry, walk_directory::Error>| {
                salsa::attach_allow_change(&*db, || {
                    db.unwind_if_revision_cancelled();

                    match entry {
                        Ok(entry) => {
                            if incremental_paths.as_ref().is_some_and(|incremental_paths| {
                                !should_visit_incremental_path(entry.path(), incremental_paths)
                            }) {
                                return WalkState::Skip;
                            }

                            let match_mode = if entry.depth() == 0 && force_exclude {
                                // The walk starts here, so we haven't checked the root's ancestors for exclusions.
                                GlobFilterCheckMode::WithAncestors
                            } else {
                                GlobFilterCheckMode::TopDown
                            };

                            // Paths passed on the command line bypass the filters unless `--force-exclude` is set.
                            let apply_filters = entry.depth() > 0 || force_exclude;
                            if entry.file_type().is_directory() {
                                if apply_filters {
                                    let directory_included =
                                        filter.is_directory_maybe_included(entry.path(), match_mode);
                                    return match directory_included {
                                        IncludeResult::Included { .. } => WalkState::Continue,
                                        IncludeResult::Excluded => {
                                            tracing::debug!(
                                                "Skipping directory '{path}' because it is excluded by \
                                                a default or `src.exclude` pattern",
                                                path = entry.path()
                                            );
                                            WalkState::Skip
                                        }
                                        IncludeResult::NotIncluded => {
                                            tracing::debug!(
                                                "Skipping directory `{path}` because it doesn't match \
                                                any `src.include` pattern or path specified on the CLI",
                                                path = entry.path()
                                            );
                                            WalkState::Skip
                                        }
                                    };
                                }
                            } else {
                                if apply_filters {
                                    match filter.is_file_included(entry.path(), match_mode) {
                                        include_result @ IncludeResult::Included { .. } => {
                                            // Ignore any non python files to avoid creating too many entries in `Files`.
                                            // Unless the file is explicitly passed on the CLI or a literal match in the `include`, we then always assume it's a file ty can analyze
                                            if entry.depth() > 0
                                                && !include_result
                                                    .should_index_file(db.system(), entry.path())
                                            {
                                                return WalkState::Skip;
                                            }
                                        }
                                        IncludeResult::Excluded => {
                                            tracing::debug!(
                                                "Ignoring file `{path}` because it is excluded by \
                                                a default or `src.exclude` pattern.",
                                                path = entry.path()
                                            );
                                            return WalkState::Skip;
                                        }
                                        IncludeResult::NotIncluded => {
                                            tracing::debug!(
                                                "Ignoring file `{path}` because it doesn't match any \
                                                `src.include` pattern or path specified on the CLI.",
                                                path = entry.path()
                                            );
                                            return WalkState::Skip;
                                        }
                                    }
                                }

                                // If this returns `Err`, then the file was deleted between now and when the walk callback was called.
                                // We can ignore this.
                                if let Ok(file) = system_path_to_file(&*db, entry.path()) {
                                    let is_script = script_tag(&*db, file).is_some();
                                    if apply_filters && exclude_scripts && is_script {
                                        tracing::debug!(
                                            "Ignoring PEP 723 script `{path}` \
                                            because `exclude-scripts` is enabled.",
                                            path = entry.path()
                                        );
                                        return WalkState::Skip;
                                    }

                                    files.lock().unwrap().push(IndexedFile { file, is_script });
                                }
                            }
                        }
                        Err(error) => {
                            let error = match error.kind() {
                                ErrorKind::Loop { .. } => {
                                    unreachable!(
                                        "Loops shouldn't be possible without following symlinks."
                                    )
                                }
                                ErrorKind::Io { path, err } => {
                                    if let Some(path) = path {
                                        WalkError::IOPathError {
                                            path: path.clone(),
                                            error: err.to_string(),
                                        }
                                    } else {
                                        WalkError::IOError {
                                            error: err.to_string(),
                                        }
                                    }
                                }
                                ErrorKind::NonUtf8Path { path } => {
                                    WalkError::NonUtf8Path { path: path.clone() }
                                }
                            };

                            diagnostics.lock().unwrap().push(error.to_diagnostic());
                        }
                    }

                    WalkState::Continue
                })
            };
            // The OS walker joins its workers with unwrap(), losing the Salsa cancellation
            // payload if it unwinds across a worker thread. Propagate it on the caller instead.
            Box::new(move |entry| match salsa::Cancelled::catch(AssertUnwindSafe(|| visit(entry))) {
                Ok(state) => state,
                Err(reason) => {
                    let _ = cancellation.set(reason);
                    WalkState::Quit
                }
            })
        });

        if let Some(reason) = cancellation.into_inner() {
            std::panic::resume_unwind(Box::new(reason));
        }
        (
            files.into_inner().unwrap(),
            diagnostics.into_inner().unwrap(),
        )
    }
}

pub(crate) fn create_walker_builder<I, T>(db: &dyn Db, paths: I) -> Option<WalkDirectoryBuilder>
where
    I: IntoIterator<Item = T>,
    T: AsRef<SystemPath>,
{
    let mut paths = paths.into_iter();

    let mut builder = db
        .system()
        .walk_directory(paths.next()?.as_ref())
        .standard_filters(db.project().settings(db).src().respect_ignore_files)
        .ignore_hidden(false);

    for path in paths {
        builder = builder.add(path);
    }

    Some(builder)
}

fn should_visit_incremental_path(
    path: &SystemPath,
    incremental_paths: &BTreeSet<SystemPathBuf>,
) -> bool {
    let incremental_path_is_ancestor = incremental_paths
        .range(..=path.to_path_buf())
        .next_back()
        .is_some_and(|incremental_path| path.starts_with(incremental_path));
    let incremental_path_is_descendant = incremental_paths
        .range(path.to_path_buf()..)
        .next()
        .is_some_and(|incremental_path| incremental_path.starts_with(path));

    incremental_path_is_ancestor || incremental_path_is_descendant
}

#[derive(Error, Debug, Clone, get_size2::GetSize)]
enum WalkError {
    #[error("`{path}`: {error}")]
    IOPathError { path: SystemPathBuf, error: String },

    #[error("Failed to walk project directory: {error}")]
    IOError { error: String },

    #[error("`{path}` is not a valid UTF-8 path")]
    NonUtf8Path { path: PathBuf },
}
impl WalkError {
    fn to_diagnostic(&self) -> Diagnostic {
        Diagnostic::new(DiagnosticId::Io, Severity::Error, self)
    }
}

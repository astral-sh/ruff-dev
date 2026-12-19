use std::sync::Arc;

use ruff_db::files::File;
use ruff_db::system::{SystemPath, SystemPathBuf};
use ty_combine::Combine;
use ty_python_semantic::AnalysisSettings;
use ty_python_semantic::lint::RuleSelection;

use crate::metadata::options::{
    AnalysisOptionsContext, InnerOverrideOptions, Options, OutputFormat,
};
use crate::script::inline_script_options;
use crate::{Db, Project, glob::IncludeExcludeFilter};

/// The resolved [`super::Options`] for the project.
///
/// Unlike [`super::Options`], the struct has default values filled in and
/// uses representations that are optimized for reads (instead of preserving the source representation).
/// It's also not required that this structure precisely resembles the TOML schema, although
/// it's encouraged to use a similar structure.
///
/// Prefer queries for individual settings when checking files. Reading all the settings
/// would invalidate the result on unrelated changes, such as a different output format.
///
/// Settings that are part of [`ty_python_core::program::ProgramSettings`] are not included here.
#[derive(Clone, Debug, Eq, PartialEq, get_size2::GetSize)]
pub struct Settings {
    pub(super) baseline: Option<SystemPathBuf>,
    pub(super) rules: Arc<RuleSelection>,
    pub(super) terminal: TerminalSettings,
    pub(super) src: SrcSettings,
    pub(super) analysis: Arc<AnalysisSettings>,

    /// Settings for configuration overrides that apply to specific file patterns.
    ///
    /// Each override can specify include/exclude patterns and rule configurations
    /// that apply to matching files. Multiple overrides can match the same file,
    /// with later overrides taking precedence.
    pub(super) overrides: Vec<Override>,
}

impl Settings {
    pub fn baseline(&self) -> Option<&SystemPath> {
        self.baseline.as_deref()
    }

    pub(crate) fn src(&self) -> &SrcSettings {
        &self.src
    }

    pub fn terminal(&self) -> &TerminalSettings {
        &self.terminal
    }

    fn overrides(&self) -> &[Override] {
        &self.overrides
    }
}

#[salsa::tracked]
impl Project {
    /// Returns the configured baseline path, if any.
    ///
    /// Every file check consults the baseline, even if only to see that it's disabled.
    #[salsa::tracked(returns(as_deref), heap_size=ruff_memory_usage::heap_size)]
    pub(crate) fn baseline_path(self, db: &dyn Db) -> Option<SystemPathBuf> {
        self.settings(db).baseline.clone()
    }

    /// Returns the project rules before applying file overrides.
    #[salsa::tracked(returns(deref), heap_size=ruff_memory_usage::heap_size)]
    pub fn rules(self, db: &dyn Db) -> Arc<RuleSelection> {
        Arc::clone(&self.settings(db).rules)
    }

    /// Returns the project analysis settings before applying file overrides.
    #[salsa::tracked(returns(deref), heap_size=ruff_memory_usage::heap_size)]
    fn analysis(self, db: &dyn Db) -> Arc<AnalysisSettings> {
        Arc::clone(&self.settings(db).analysis)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, get_size2::GetSize)]
pub struct TerminalSettings {
    pub output_format: OutputFormat,
    pub error_on_warning: bool,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            output_format: OutputFormat::default(),
            error_on_warning: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, get_size2::GetSize)]
pub struct SrcSettings {
    pub(crate) respect_ignore_files: bool,
    pub(crate) exclude_scripts: bool,
    pub(crate) files: IncludeExcludeFilter,
}
impl SrcSettings {
    pub(crate) fn default(project_root: &SystemPath) -> Self {
        Self {
            respect_ignore_files: true,
            exclude_scripts: false,
            files: IncludeExcludeFilter::default_for_root(project_root),
        }
    }
}

/// A single configuration override that applies to files matching specific patterns.
#[derive(Debug, Clone, PartialEq, Eq, get_size2::GetSize)]
pub struct Override {
    /// File pattern filter to determine which files this override applies to.
    pub(super) files: IncludeExcludeFilter,

    /// The raw options as specified in the configuration (minus `include` and `exclude`.
    /// Necessary to merge multiple overrides if necessary.
    pub(super) options: Arc<InnerOverrideOptions>,

    /// Pre-resolved rule selection for this override alone.
    /// Used for efficient lookup when only this override matches a file.
    pub(super) settings: Arc<OverrideSettings>,
}

impl Override {
    /// Returns whether this override applies to the given file path.
    fn matches_file(&self, path: &SystemPath) -> bool {
        use crate::glob::{GlobFilterCheckMode, IncludeResult};

        matches!(
            self.files
                .is_file_included(path, GlobFilterCheckMode::Adhoc),
            IncludeResult::Included { .. }
        )
    }
}

/// Resolves the settings for a given file.
#[salsa::tracked(returns(ref), heap_size=ruff_memory_usage::heap_size)]
pub(crate) fn file_settings(db: &dyn Db, file: File) -> FileSettings {
    if let Some(options) = inline_script_options(db, file)
        && crate::is_project_file(db, file)
    {
        return FileSettings::File(Arc::new(OverrideSettings::from_script_options(db, options)));
    }

    let project = db.project();

    let settings = project.settings(db);

    let path = match file.path(db) {
        ruff_db::files::FilePath::System(path) => path,
        ruff_db::files::FilePath::SystemVirtual(_) | ruff_db::files::FilePath::Vendored(_) => {
            return FileSettings::Global;
        }
    };

    let mut matching_overrides = settings
        .overrides()
        .iter()
        .filter(|over| over.matches_file(path));

    let Some(first) = matching_overrides.next() else {
        // If the file matches no override, it uses the global settings.
        return FileSettings::Global;
    };

    let Some(second) = matching_overrides.next() else {
        tracing::debug!("Applying override for file `{path}`: {}", first.files);
        // If the file matches only one override, return that override's settings.
        return FileSettings::File(Arc::clone(&first.settings));
    };

    let mut filters = tracing::enabled!(tracing::Level::DEBUG)
        .then(|| format!("({}), ({})", first.files, second.files));

    let mut overrides = vec![Arc::clone(&first.options), Arc::clone(&second.options)];

    for over in matching_overrides {
        use std::fmt::Write;

        if let Some(filters) = &mut filters {
            let _ = write!(filters, ", ({})", over.files);
        }

        overrides.push(Arc::clone(&over.options));
    }

    if let Some(filters) = &filters {
        tracing::debug!("Applying multiple overrides for file `{path}`: {filters}");
    }

    merge_overrides(db, overrides, ())
}

/// Merges multiple override options, caching the result.
///
/// Overrides often apply to multiple files. This query ensures that we avoid
/// resolving the same override combinations multiple times.
///
/// ## What's up with the `()` argument?
///
/// This is to make Salsa happy because it requires that queries with only a single argument
/// take a salsa-struct as argument, which isn't the case here. The `()` enables salsa's
/// automatic interning for the arguments.
#[salsa::tracked(returns(clone), heap_size=ruff_memory_usage::heap_size)]
fn merge_overrides(db: &dyn Db, overrides: Vec<Arc<InnerOverrideOptions>>, _: ()) -> FileSettings {
    let mut overrides = overrides.into_iter().rev();
    let mut merged = (*overrides.next().unwrap()).clone();

    for option in overrides {
        merged.combine_with((*option).clone());
    }

    let metadata = db.project().metadata(db);

    // Merge with the project level options by replaying the individual options
    // in the correct precedence order.
    for options in metadata
        .options_in_precedence_order(metadata.options(), metadata.uv_workspace_options.as_deref())
    {
        merged.rules.combine_with(options.rules.clone());
        merged.analysis.combine_with(options.analysis.clone());
    }

    if merged.rules.is_none() && merged.analysis.is_none() {
        return FileSettings::Global;
    }

    let rules = merged.rules.unwrap_or_default();
    let analysis = merged.analysis.unwrap_or_default();

    let rules = rules.to_rule_selection(db);
    // The analysis options were already validated when building the individual overrides.
    let analysis = analysis.to_settings(db, AnalysisOptionsContext::Override, &mut Vec::new());

    FileSettings::File(Arc::new(OverrideSettings { rules, analysis }))
}

/// The resolved settings for a file.
#[derive(Debug, Eq, PartialEq, Clone, get_size2::GetSize)]
pub(crate) enum FileSettings {
    /// The file uses the global settings. Adding an override for another file can leave
    /// this result unchanged. Reading all of `Project::settings` here would defeat that reuse.
    /// Keeping rules and analysis separate also protects queries that only read analysis
    /// settings when a rule changes.
    Global,

    /// The file has specific override settings.
    File(Arc<OverrideSettings>),
}

impl FileSettings {
    pub(crate) fn rules<'a>(&'a self, db: &'a dyn Db) -> &'a RuleSelection {
        match self {
            FileSettings::Global => db.project().rules(db),
            FileSettings::File(override_settings) => &override_settings.rules,
        }
    }

    pub(crate) fn analysis<'a>(&'a self, db: &'a dyn Db) -> &'a AnalysisSettings {
        match self {
            FileSettings::Global => db.project().analysis(db),
            FileSettings::File(override_settings) => &override_settings.analysis,
        }
    }
}

#[derive(Debug, Eq, PartialEq, Clone, get_size2::GetSize)]
pub struct OverrideSettings {
    pub(super) rules: RuleSelection,
    pub(super) analysis: AnalysisSettings,
}

impl OverrideSettings {
    /// Resolves rules and analysis settings using the script's inline `[tool.ty]` table
    /// in place of the project configuration. In descending order of precedence, the layers
    /// are CLI or LSP options, the inline table, user configuration, and fallback options.
    fn from_script_options(db: &dyn Db, options: &Options) -> Self {
        let mut rules = None;
        let mut analysis = None;
        for layer in db
            .project()
            .metadata(db)
            .options_in_precedence_order(options, None)
        {
            rules.combine_with(layer.rules.clone());
            analysis.combine_with(layer.analysis.clone());
        }

        let rules = rules.unwrap_or_default().to_rule_selection(db);
        let mut diagnostics = Vec::new();
        let analysis = analysis.unwrap_or_default().to_settings(
            db,
            AnalysisOptionsContext::TopLevel,
            &mut diagnostics,
        );
        // Script resolution reports the error. Editor features use default analysis settings.
        let analysis = if diagnostics.is_empty() {
            analysis
        } else {
            AnalysisSettings::default()
        };
        Self { rules, analysis }
    }
}

#[cfg(test)]
mod tests {
    use ruff_db::files::system_path_to_file;
    use ruff_db::system::DbWithWritableSystem as _;
    use ruff_db::testing::assert_function_query_was_not_run;
    use salsa::Setter;
    use ty_python_semantic::Db as _;

    use crate::db::testing::TestDb;
    use crate::{Db as _, ProjectMetadata, check_file_impl};

    #[test]
    fn changing_terminal_settings_reuses_file_diagnostics() -> anyhow::Result<()> {
        let mut db = TestDb::new(ProjectMetadata::new("test", "/project".into()));
        db.write_file("/project/test.py", "x: int = 'wrong'\n")?;
        let file = system_path_to_file(&db, "/project/test.py")?;
        assert_eq!(db.check_file(file).len(), 1);
        db.take_salsa_events();

        let project = db.project();
        let mut settings = project.settings(&db).clone();
        settings.terminal.output_format = super::OutputFormat::Concise;
        project.set_settings(&mut db).to(Box::new(settings));

        assert_eq!(db.check_file(file).len(), 1);
        let events = db.take_salsa_events();
        assert_function_query_was_not_run(&db, check_file_impl, db.program_file(file), &events);
        Ok(())
    }
}
